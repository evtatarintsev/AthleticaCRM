import { randomInt } from "node:crypto";
import { expect, request as playwrightRequest, type APIRequestContext } from "@playwright/test";
import { z } from "zod";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { call } from "./api";
import { PROVIDER, providerCalls } from "./providers";

/**
 * Кабинет клиента в API-сценариях: вход по коду, который сервер отдал заглушке Telegram Gateway
 * (`stand/wiremock/`), без записи в базу. Один номер получает код не чаще раза в минуту, поэтому у сценария
 * свой номер на каждый вход ([randomPhone]).
 */

/** Адрес кабинета клиента на стенде: API кабинета отвечает только на этом хосте. */
export const CABINET_URL = "https://clients.e2e.test";

/**
 * Случайный российский номер из диапазона `7900…` (только цифры): нормализация снимков заменяет такие
 * номера метками `<phone:N>`.
 */
export function randomPhone(): string {
  return `7900${String(randomInt(0, 10_000_000)).padStart(7, "0")}`;
}

/** Клиент API кабинета без сессии; [headers] — заголовки каждого запроса (например, `Authorization`). */
export function cabinet(headers: Record<string, string> = {}): Promise<APIRequestContext> {
  return playwrightRequest.newContext({
    baseURL: CABINET_URL,
    ignoreHTTPSErrors: true,
    extraHTTPHeaders: headers,
  });
}

/** Включает кабинет организации сотрудника [request]. */
export async function enableClientApp(request: APIRequestContext): Promise<void> {
  await call(request, "client-app-admin/set-enabled", { enabled: true });
}

/** Клиент организации с номером телефона. */
export interface PhoneClient {
  /** Идентификатор клиента. */
  readonly clientId: string;
  /** Номер телефона клиента, только цифры. */
  readonly phone: string;
}

/** Создаёт в организации сотрудника [request] клиента [name] со случайным номером [phone]. */
export async function phoneClient(
  request: APIRequestContext,
  name: string,
  phone: string = randomPhone(),
): Promise<PhoneClient> {
  const clientId = uuidv7();
  await call(request, "clients/create", {
    id: clientId,
    name,
    gender: "MALE",
    contacts: [{ type: "PHONE", value: `+${phone}` }],
  });
  return { clientId, phone };
}

/** Тело вызова `sendVerificationMessage` Telegram Gateway: номер и код. */
const GatewayCodeSchema = z.object({ phone_number: z.string(), code: z.string() });

/** Коды входа, которые сервер отправил заглушке Telegram Gateway на номер [phone], по порядку. */
export async function sentCodes(request: APIRequestContext, phone: string): Promise<string[]> {
  const calls = await providerCalls(request, `${PROVIDER.telegramGateway}/sendVerificationMessage`);
  return calls
    .map((it) => GatewayCodeSchema.parse(JSON.parse(it.body)))
    .filter((it) => it.phone_number === `+${phone}`)
    .map((it) => it.code);
}

/** Выпущенный код входа и версия условий, которую надо принять при первом входе. */
export interface IssuedCode {
  /** Код из перехваченного вызова Telegram Gateway. */
  readonly code: string;
  /** Текущая версия условий из ответа `request-code`. */
  readonly termsVersion: string;
}

/**
 * Запрашивает код входа на номер [phone] от клиента кабинета [api] и ждёт, пока фоновая доставка
 * отдаст его заглушке Telegram Gateway. Код уходит, только если у номера есть приглашение в организации
 * с включённым кабинетом: иначе платить за него некому.
 */
export async function requestCode(api: APIRequestContext, phone: string): Promise<IssuedCode> {
  const before = (await sentCodes(api, phone)).length;
  const { sent, termsVersion } = await call(api, "client-app/auth/request-code", {
    phone: `+${phone}`,
  });
  expect(sent, `код на +${phone} не выпущен: лимит частоты`).toBe(true);
  let codes: string[] = [];
  await expect
    .poll(async () => {
      codes = await sentCodes(api, phone);
      return codes.length;
    })
    .toBe(before + 1);
  return { code: codes[codes.length - 1] ?? "", termsVersion };
}

/** Входит в кабинет номером [phone] по коду из Telegram, принимая условия; сессия — в cookie [api]. */
export async function signIn(api: APIRequestContext, phone: string): Promise<void> {
  const { code, termsVersion } = await requestCode(api, phone);
  await call(api, "client-app/auth/login", {
    phone: `+${phone}`,
    code,
    acceptedTermsVersion: termsVersion,
  });
}

/** Клиент, подключённый к кабинету: его сессия в кабинете и профиль. */
export interface ConnectedClient extends PhoneClient {
  /** Клиент API кабинета с сессией клиента. */
  readonly api: APIRequestContext;
  /** Организация профиля. */
  readonly orgId: string;
}

/**
 * Включает кабинет организации сотрудника [request], приглашает нового клиента [name], входит в кабинет
 * по его номеру и подключает приглашение.
 */
export async function connectedClient(
  request: APIRequestContext,
  name: string,
): Promise<ConnectedClient> {
  await enableClientApp(request);
  const client = await phoneClient(request, name);
  await call(request, "client-app-admin/invite", { clientId: client.clientId });
  const api = await cabinet();
  await signIn(api, client.phone);
  const { invitations } = await call(api, "client-app/invitations", undefined);
  const orgId = invitations[0]?.orgId ?? "";
  await call(api, "client-app/connect", { orgId });
  return { ...client, api, orgId };
}
