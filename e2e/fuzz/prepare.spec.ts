import { randomInt, randomUUID } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  expect,
  request as playwrightRequest,
  test,
  type APIRequestContext,
} from "@playwright/test";
import { z } from "zod";
import {
  ClientAppInvitationsResponseSchema,
  ClientAppRequestCallResponseSchema,
  ClientAppTokensResponseSchema,
} from "../../cabinet/web/src/api/generated/contracts";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { call } from "../support/api";
import { enableCabinet } from "../support/db";
import { OWNER_PASSWORD, uniqueEmail } from "../support/fixtures";

/** Каталог, куда подготовка пишет учётные данные прогона фаззера; compose передаёт их сервису `schemathesis`. */
const RUN_DIR = join(import.meta.dirname, ".run");

/** Адрес кабинета клиента на стенде. */
const CABINET_URL = "https://clients.e2e.test";

/** POST [path] кабинета с телом [data] от сессии [client]: ожидает 200 и декодирует ответ схемой [schema]. */
async function cabinetPost<T>(
  client: APIRequestContext,
  path: string,
  data: unknown,
  schema: z.ZodType<T>,
): Promise<T> {
  const response = await client.post(`/api/${path}`, { data });
  expect(response.status(), `${path}: ${await response.text()}`).toBe(200);
  return schema.parse(await response.json());
}

/**
 * Готовит данные для фаззера (`e2e/fuzz/schemathesis.toml`): организацию, от имени владельца которой идёт
 * прогон CRM, и подключённого к кабинету клиента этой организации для прогона кабинета. Пишет `.run/fuzz.env`.
 */
test("организация и клиент кабинета для прогона фаззера", async ({ request }) => {
  const username = uniqueEmail("fuzz");
  const companyName = `Клуб фаззера ${randomUUID().slice(0, 8)}`;
  await call(request, "auth/sign-up", {
    companyName,
    userName: "Владелец фаззера",
    login: username,
    password: OWNER_PASSWORD,
    timezone: "Europe/Moscow",
    currency: "RUB",
  });
  const { branches } = await call(request, "auth/my-branches", undefined);
  const branch = branches[0];
  if (branch === undefined) {
    throw new Error("У новой организации нет филиала");
  }

  const phone = `+79${String(randomInt(0, 1_000_000_000)).padStart(9, "0")}`;
  const clientId = uuidv7();
  await call(request, "clients/create", {
    id: clientId,
    name: "Клиент фаззера",
    gender: "MALE",
    contacts: [{ type: "PHONE", value: phone }],
  });
  await enableCabinet(companyName);
  await call(request, "client-app-admin/invite", { clientId });

  // вход звонком: заглушка sms.ru стенда (stand/wiremock/) сразу подтверждает звонок
  const client = await playwrightRequest.newContext({
    baseURL: CABINET_URL,
    ignoreHTTPSErrors: true,
  });
  const { termsVersion, callSecret } = await cabinetPost(
    client,
    "client-app/auth/request-call",
    { phone },
    ClientAppRequestCallResponseSchema,
  );
  let login: Awaited<ReturnType<APIRequestContext["post"]>> | undefined;
  await expect(async () => {
    login = await client.post("/api/client-app/auth/mobile/login", {
      data: { phone, callSecret, acceptedTermsVersion: termsVersion },
    });
    expect(login.status()).toBe(200);
  }).toPass({ timeout: 30_000 });
  const tokens = ClientAppTokensResponseSchema.parse(await login?.json());

  const bearer = { Authorization: `Bearer ${tokens.accessToken}` };
  const invitations = await client.get("/api/client-app/invitations", { headers: bearer });
  expect(invitations.status(), await invitations.text()).toBe(200);
  const invitation = ClientAppInvitationsResponseSchema.parse(await invitations.json())
    .invitations[0];
  if (invitation === undefined) {
    throw new Error("Клиенту фаззера не пришло приглашение");
  }
  const connect = await client.post("/api/client-app/connect", {
    data: { orgId: invitation.orgId },
    headers: bearer,
  });
  expect(connect.status(), await connect.text()).toBe(200);
  await client.dispose();

  mkdirSync(RUN_DIR, { recursive: true });
  writeFileSync(
    join(RUN_DIR, "fuzz.env"),
    [
      `FUZZ_EMPLOYEE_USERNAME=${username}`,
      `FUZZ_EMPLOYEE_PASSWORD=${OWNER_PASSWORD}`,
      `FUZZ_EMPLOYEE_BRANCH_ID=${branch.id}`,
      `FUZZ_CLIENT_REFRESH_TOKEN=${tokens.refreshToken}`,
      "",
    ].join("\n"),
  );
});
