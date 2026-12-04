import { expect, type APIRequestContext } from "@playwright/test";
import { z } from "zod";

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

/** Ход сценарной модели: текстовый ответ или вызов инструмента [name] с аргументами [arguments]. */
export type LlmReply = { text: string } | { tool: string; arguments: Record<string, unknown> };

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
