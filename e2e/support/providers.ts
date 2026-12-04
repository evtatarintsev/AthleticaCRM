import { randomInt } from "node:crypto";
import { expect, type APIRequestContext } from "@playwright/test";
import { z } from "zod";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { call } from "./api";

/**
 * Заглушка внешних провайдеров стенда (WireMock, `stand/wiremock/`, спека `e2e-test-hooks`):
 * Telegram Bot API, Telegram Gateway, SMS Aero, sms.ru, API ЮKassa и OpenAI-совместимый LLM.
 */
const ADMIN = "http://wiremock:8080/__admin";

/** Префиксы адресов провайдеров в заглушке; совпадают с `*_API_URL` в `stand/e2e.env`. */
export const PROVIDER = {
  telegramBot: "/telegram-bot",
  telegramGateway: "/telegram-gateway",
  smsAero: "/smsaero/v2",
  smsRu: "/smsru",
  yookassa: "/yookassa",
  llm: "/v1/chat/completions",
} as const;

/**
 * Регистрирует в заглушке ответ API ЮKassa на запрос платежа [paymentId]: статус `succeeded` и сумма
 * [rubles] рублей. Без него заглушка отвечает на запрос платежа `404`, как на неизвестный.
 */
export async function stubYookassaPaidPayment(
  request: APIRequestContext,
  paymentId: string,
  rubles: number,
): Promise<void> {
  const response = await request.post(`${ADMIN}/mappings`, {
    data: {
      request: { method: "GET", urlPath: `${PROVIDER.yookassa}/payments/${paymentId}` },
      response: {
        status: 200,
        headers: { "Content-Type": "application/json" },
        jsonBody: {
          id: paymentId,
          status: "succeeded",
          paid: true,
          amount: { value: rubles.toFixed(2), currency: "RUB" },
          test: true,
        },
      },
    },
  });
  expect(response.status(), `wiremock mappings: ${await response.text()}`).toBe(201);
}

/** Запрос из журнала WireMock. */
const LoggedRequestSchema = z.object({
  method: z.string(),
  url: z.string(),
  body: z.string(),
  loggedDate: z.number(),
});

/** Ответ поиска по журналу WireMock. */
const FindRequestsSchema = z.object({ requests: z.array(LoggedRequestSchema) });

/** Принятый заглушкой вызов провайдера. */
export interface ProviderCall {
  /** HTTP-метод. */
  method: string;
  /** Путь без query, например `/smsru/callcheck/add`. */
  path: string;
  /** Параметры query. */
  query: URLSearchParams;
  /** Тело запроса как текст. */
  body: string;
}

/**
 * Вызовы провайдера, принятые заглушкой, путь которых совпадает с регулярным выражением
 * [pathPattern] (синтаксис Java, как у WireMock `urlPathPattern`), в порядке поступления.
 * Журнал общий для параллельных тестов: отбирать свои вызовы по номеру, токену или тексту.
 */
export async function providerCalls(
  request: APIRequestContext,
  pathPattern: string,
): Promise<ProviderCall[]> {
  const response = await request.post(`${ADMIN}/requests/find`, {
    data: { urlPathPattern: pathPattern },
  });
  expect(response.status(), `wiremock requests/find: ${await response.text()}`).toBe(200);
  return FindRequestsSchema.parse(await response.json())
    .requests.sort((a, b) => a.loggedDate - b.loggedDate)
    .map(({ method, url, body }) => {
      const parsed = new URL(url, "http://wiremock");
      return { method, path: parsed.pathname, query: parsed.searchParams, body };
    });
}

/**
 * Ход сценарной модели: текстовый ответ или вызов инструмента [name] с аргументами [arguments].
 * Строковые аргументы могут содержать шаблоны WireMock (например [SOURCE_ID]): ответ проходит через
 * `response-template`, и шаблон подставляет значение из запроса сервера.
 */
export type LlmReply = { text: string } | { tool: string; arguments: Record<string, unknown> };

/**
 * Шаблон WireMock: `sourceId` источника импорта из сообщения, которое сервер отправил модели.
 * Сервер выдаёт его сам, поэтому сценарий узнаёт его только так.
 */
export const SOURCE_ID =
  "{{regexExtract request.body 'sourceId[^0-9a-f]{1,8}([0-9a-f-]{36})' 'found'}}{{found.0}}";

/**
 * Регистрирует для сценарной модели ответы [replies], которые она отдаёт по очереди на запросы,
 * содержащие [marker] (уникальная ASCII-строка в тексте сообщения пользователя, например
 * `e2e-${uuidv7()}`): весь диалог несёт этот текст, поэтому параллельные сценарии не мешают друг
 * другу. После последнего ответа модель повторяет его.
 */
export async function stubLlm(
  request: APIRequestContext,
  marker: string,
  replies: LlmReply[],
): Promise<void> {
  for (const [index, reply] of replies.entries()) {
    const response = await request.post(`${ADMIN}/mappings`, {
      data: {
        priority: 1,
        scenarioName: marker,
        requiredScenarioState: index === 0 ? "Started" : `step-${String(index)}`,
        ...(index < replies.length - 1 ? { newScenarioState: `step-${String(index + 1)}` } : {}),
        request: {
          method: "POST",
          url: PROVIDER.llm,
          bodyPatterns: [{ contains: marker }],
        },
        response: {
          status: 200,
          headers: { "Content-Type": "application/json" },
          jsonBody: completion(reply, index),
          transformers: ["response-template"],
        },
      },
    });
    expect(response.status(), `wiremock mappings: ${await response.text()}`).toBe(201);
  }
}

/** Ответ `chat.completion` OpenAI с ходом [reply]; [index] различает идентификаторы вызовов. */
function completion(reply: LlmReply, index: number): unknown {
  const message =
    "text" in reply
      ? { role: "assistant", content: reply.text }
      : {
          role: "assistant",
          content: null,
          tool_calls: [
            {
              id: `call_${String(index)}`,
              type: "function",
              function: { name: reply.tool, arguments: JSON.stringify(reply.arguments) },
            },
          ],
        };
  return {
    id: `chatcmpl-${String(index)}`,
    object: "chat.completion",
    created: 0,
    model: "e2e",
    choices: [{ index: 0, message, finish_reason: "text" in reply ? "stop" : "tool_calls" }],
    usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
  };
}

/**
 * Подключает организации сотрудника [request] канал SMS Aero с подписью `E2E`, которую заглушка отдаёт
 * одобренной. Возвращает идентификатор канала.
 */
export async function smsAeroChannel(request: APIRequestContext, name = "SMS"): Promise<string> {
  const id = uuidv7();
  await call(request, "channels/create", {
    id,
    name,
    config: { type: "sms_aero_sms", email: "sms@e2e.test", apiKey: "e2e", sign: "E2E" },
  });
  return id;
}

/** Тело вызова `sms/send` SMS Aero. */
const SmsAeroSendSchema = z.object({ number: z.string(), text: z.string(), sign: z.string() });

/** SMS, отправленные через заглушку SMS Aero на номер [phone] (только цифры), по порядку. */
export async function smsSent(
  request: APIRequestContext,
  phone: string,
): Promise<z.infer<typeof SmsAeroSendSchema>[]> {
  const calls = await providerCalls(request, `${PROVIDER.smsAero}/sms/send`);
  return calls
    .map((it) => SmsAeroSendSchema.parse(JSON.parse(it.body)))
    .filter((it) => it.number.replace(/\D/g, "") === phone);
}

/**
 * Новый уникальный токен Telegram-бота: заглушка принимает любой, а канал не даст подключить токен дважды.
 * Хвост постоянный: маска токена в списке каналов — последние символы.
 */
export function telegramToken(): string {
  return `${String(randomInt(1_000_000, 2_000_000_000))}:${uuidv7()}-e2e`;
}

/** Личное сообщение боту: чат [chatId] собеседника [firstName] с текстом [text]. */
export interface TelegramInbound {
  /** Идентификатор личного чата. */
  readonly chatId: number;
  /** Имя собеседника. */
  readonly firstName: string;
  /** Текст сообщения. */
  readonly text: string;
}

/**
 * Регистрирует для бота [token] одно обновление `getUpdates` с сообщением [message]: первый опрос
 * бота получает его, следующие — общий пустой ответ заглушки.
 */
export async function stubTelegramInbound(
  request: APIRequestContext,
  token: string,
  message: TelegramInbound,
): Promise<void> {
  const update = {
    update_id: 1,
    message: {
      message_id: 1,
      date: 0,
      from: { id: message.chatId, is_bot: false, first_name: message.firstName },
      chat: { id: message.chatId, type: "private" },
      text: message.text,
    },
  };
  const response = await request.post(`${ADMIN}/mappings`, {
    data: {
      priority: 1,
      scenarioName: token,
      requiredScenarioState: "Started",
      newScenarioState: "delivered",
      request: { method: "POST", url: `${PROVIDER.telegramBot}/bot${token}/getUpdates` },
      response: {
        status: 200,
        headers: { "Content-Type": "application/json" },
        jsonBody: { ok: true, result: [update] },
      },
    },
  });
  expect(response.status(), `wiremock mappings: ${await response.text()}`).toBe(201);
}

/** Тело вызова `sendMessage` Telegram Bot API. */
const TelegramSendSchema = z.object({
  chat_id: z.union([z.string(), z.number()]),
  text: z.string(),
});

/** Сообщения, отправленные ботом [token] через заглушку, по порядку. */
export async function telegramSent(
  request: APIRequestContext,
  token: string,
): Promise<z.infer<typeof TelegramSendSchema>[]> {
  const calls = await providerCalls(request, `${PROVIDER.telegramBot}/bot[^/]+/sendMessage`);
  return calls
    .filter((it) => it.path === `${PROVIDER.telegramBot}/bot${token}/sendMessage`)
    .map((it) => TelegramSendSchema.parse(JSON.parse(it.body)));
}
