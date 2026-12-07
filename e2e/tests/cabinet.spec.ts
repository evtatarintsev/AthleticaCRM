import { randomInt } from "node:crypto";
import { request as playwrightRequest, type Page } from "@playwright/test";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { call } from "../support/api";
import { enableCabinet, setKnownCode } from "../support/db";
import { expect, test, type Owner } from "../support/fixtures";
import { c, t } from "../support/i18n";
import { PROVIDER, providerCalls } from "../support/providers";

/** Адрес кабинета клиента на стенде. */
const CABINET_URL = "https://clients.e2e.test";

test("хост кабинета отдаёт кабинет и закрыт от поисковиков", async ({ page }) => {
  const response = await page.goto(CABINET_URL);

  expect(response?.headers()["x-robots-tag"]).toBe("noindex, nofollow");
  await expect(page.getByRole("heading", { name: c["signIn.phoneTitle"] })).toBeVisible();
});

test("маршруты CRM с хоста кабинета недоступны", async () => {
  const context = await playwrightRequest.newContext({
    baseURL: CABINET_URL,
    ignoreHTTPSErrors: true,
  });

  expect((await context.get("/api/auth/me")).status()).toBe(404);
  expect((await context.get("/api/client-app-admin/settings")).status()).toBe(404);
  await context.dispose();
});

test("API кабинета с хоста CRM недоступно: лимиты входа только на хосте кабинета", async () => {
  const context = await playwrightRequest.newContext({
    baseURL: "https://app.e2e.test",
    ignoreHTTPSErrors: true,
  });

  const requestCode = await context.post("/api/client-app/auth/request-code", { data: {} });
  expect(requestCode.status()).toBe(404);
  await context.dispose();
});

/** Вход на открытой странице кабинета [page] номером [digits] по коду в Telegram, подменённому на известный. */
async function signInByTelegram(page: Page, digits: string): Promise<void> {
  await page.getByLabel(c["signIn.phoneLabel"]).fill(`+${digits}`);
  await page.getByRole("button", { name: c["signIn.byTelegram"] }).click();
  await expect(page.getByLabel(c["signIn.codeLabel"])).toBeVisible();
  await setKnownCode(digits, "123456");
  await page.getByLabel(c["signIn.codeLabel"]).fill("123456");
  await page.getByRole("button", { name: c["signIn.login"] }).click();
}

/**
 * Вход на открытой странице кабинета [page] номером [digits] звонком: проверку запускает заглушка
 * sms.ru стенда, она же сразу подтверждает звонок, а кабинет сам опрашивает вход.
 */
async function signInByCall(page: Page, digits: string): Promise<void> {
  await page.getByLabel(c["signIn.phoneLabel"]).fill(`+${digits}`);
  await page.getByRole("button", { name: c["signIn.byCall"] }).click();
  await expect
    .poll(async () =>
      (await providerCalls(page.request, `${PROVIDER.smsRu}/callcheck/add`)).filter(
        (call) => call.query.get("phone") === digits,
      ),
    )
    .toHaveLength(1);
}

/**
 * Приглашает из карточки нового клиента организации [owner], входит в кабинет на [page] по его номеру
 * способом [signIn] и подключает приглашение. Возвращает идентификатор и имя клиента.
 */
async function connectedClient(
  page: Page,
  owner: Owner,
  signIn: (page: Page, digits: string) => Promise<void> = signInByTelegram,
): Promise<{ clientId: string; clientName: string }> {
  const digits = `79${String(randomInt(0, 1_000_000_000)).padStart(9, "0")}`;
  const clientId = uuidv7();
  const clientName = `Иван ${clientId.slice(-6)}`;
  await call(owner.api, "clients/create", {
    id: clientId,
    name: clientName,
    gender: "MALE",
    contacts: [{ type: "PHONE", value: `+${digits}` }],
  });
  await enableCabinet(owner.companyName);

  await page.goto(`/clients/${clientId}`);
  await page.getByRole("button", { name: t["clientApp.invite"], exact: true }).click();
  await expect(page.getByText(t["clientApp.notNotified"])).toBeVisible();

  await page.goto(CABINET_URL);
  await signIn(page, digits);
  await page.getByRole("button", { name: c["signIn.termsAccept"] }).click();
  await expect(page.getByText(owner.companyName)).toBeVisible();
  await page.getByRole("button", { name: c["invitations.connect"] }).click();
  return { clientId, clientName };
}

test("клиент входит в кабинет по приглашению из карточки", async ({ page, owner }) => {
  const { clientName } = await connectedClient(page, owner);

  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();
});

test("клиент входит в кабинет звонком", async ({ page, owner }) => {
  const { clientName } = await connectedClient(page, owner, signInByCall);

  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();
});

test("клиент входит в кабинет и проходит разделы меню", async ({ page, owner }) => {
  const { clientName } = await connectedClient(page, owner);
  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();
  const menu = page.getByRole("navigation", { name: c["menu.label"] });

  await menu.getByRole("button", { name: c["menu.schedule"] }).click();
  await expect(page.getByRole("heading", { name: c["schedule.title"] })).toBeVisible();
  await menu.getByRole("button", { name: c["menu.payments"] }).click();
  await expect(page.getByRole("heading", { name: c["payments.title"] })).toBeVisible();
  await menu.getByRole("button", { name: c["menu.chat"] }).click();
  await expect(page.getByText(c["chat.soon"])).toBeVisible();
  await menu.getByRole("button", { name: c["menu.more"] }).click();
  await page.getByRole("button", { name: c["more.policy"] }).click();
  await expect(page.getByRole("heading", { name: c["policy.title"] })).toBeVisible();
  await page.getByRole("button", { name: c["app.back"] }).click();
  await page.getByRole("button", { name: c["more.visits"], exact: true }).click();
  await expect(page.getByRole("heading", { name: c["visits.title"] })).toBeVisible();
  await menu.getByRole("button", { name: c["menu.home"] }).click();
  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();
});

test("клиент удаляет аккаунт кабинета и возвращается ко входу", async ({ page, owner }) => {
  const { clientName } = await connectedClient(page, owner);
  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();

  await page.getByRole("button", { name: c["menu.more"] }).click();
  await page.getByRole("button", { name: c["more.devices"] }).click();
  await expect(page.getByText(c["devices.current"])).toBeVisible();
  await page.getByRole("button", { name: c["devices.delete"] }).click();
  await page.getByRole("button", { name: c["devices.deleteConfirm"] }).click();

  await expect(page.getByRole("heading", { name: c["signIn.phoneTitle"] })).toBeVisible();
  await page.reload();
  await expect(page.getByRole("heading", { name: c["signIn.phoneTitle"] })).toBeVisible();
});

test("клиент загрузил справку в кабинете, менеджер подтвердил её в карточке", async ({
  page,
  owner,
}) => {
  await call(owner.api, "org/medical-certificates/update", { enabled: true });
  const { clientId, clientName } = await connectedClient(page, owner);
  await expect(page.getByText(`Это кабинет клиента ${clientName}`)).toBeVisible();

  await page.getByLabel(c["certificate.upload"]).setInputFiles({
    name: "spravka.jpg",
    mimeType: "image/jpeg",
    buffer: Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46]),
  });
  await expect(page.getByText(c["certificate.pending"])).toBeVisible();

  await page.goto(`/clients/${clientId}`);
  await expect(page.getByText(t["clientCard.alert.certificatePending"])).toBeVisible();
  await page.getByRole("button", { name: t["medicalCertificate.confirm"] }).last().click();
  const dialog = page.getByRole("dialog", { name: t["medicalCertificate.confirmTitle"] });
  await dialog.getByLabel(t["medicalCertificate.validUntilField"]).fill("2030-01-15");
  await dialog.getByRole("button", { name: t["action.save"] }).click();

  await expect(page.getByText("Действительна до 15.01.2030")).toBeVisible();
  await expect(page.getByRole("link", { name: "spravka.jpg" })).toBeVisible();
  await expect(page.getByText(t["clientCard.alert.certificatePending"])).toBeHidden();
});
