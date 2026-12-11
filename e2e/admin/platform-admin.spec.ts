import { randomUUID } from "node:crypto";
import { expect, test, type Page } from "@playwright/test";
import { z } from "zod";
import { call } from "../support/api";
import { insertFailedAdminEvent } from "../support/db";
import { signUp } from "../support/fixtures";

const adminOrigin = "https://admin.e2e.test";
const protectedPath = "/api/platform-admin/stats";
const credentials = [
  { username: "operator-one", password: "test-operator-one" },
  { username: "operator-two", password: "test-operator-two" },
];

const foundOrgs = z.array(z.object({ id: z.uuid() }));
const auditResult = z.array(
  z.object({ operator: z.string(), action: z.string(), succeeded: z.boolean() }),
);

async function changeBalance(page: Page, orgId: string, debit: boolean) {
  await page.getByRole("radio", { name: debit ? "Списание" : "Зачисление" }).check();
  for (const invalid of ["1.50", "0", "-1"]) {
    await page.getByLabel("Сумма в основных единицах").fill(invalid);
    await page.getByRole("button", { name: "Предпросмотр" }).click();
    await expect(page.getByRole("alert")).toContainText("положительную целую сумму");
  }
  await page.getByLabel("Сумма в основных единицах").fill(debit ? "25" : "10");
  await page.getByLabel("Описание операции").fill("Репетиция");
  await page.getByRole("button", { name: "Предпросмотр" }).click();
  await expect(page.getByText("Ожидаемый итог")).toBeVisible();
  if (!debit) {
    const concurrent = await page.request.post(
      `/api/platform-admin/balance/credit?orgId=${orgId}`,
      {
        headers: { Origin: adminOrigin },
        data: {
          amount: 1,
          description: "Параллельное зачисление",
          key: randomUUID(),
          currency: "RUB",
          before: "0",
        },
      },
    );
    expect(concurrent.status()).toBe(200);
    await page.getByRole("button", { name: "Подтвердить", exact: true }).click();
    await expect(page.getByRole("alert")).toContainText("Баланс изменился");
    await page.getByRole("button", { name: "Обновить итог" }).click();
    await expect(page.getByText("11,00 RUB", { exact: true })).toBeVisible();
  }
  await page.getByRole("button", { name: "Подтвердить", exact: true }).click();
  await expect(page.getByRole("status")).toContainText(debit ? "−14,00 RUB" : "11,00 RUB");
}

for (const httpCredentials of credentials) {
  test(`операции и журнал оператора ${httpCredentials.username}`, async ({
    browser,
    playwright,
    request,
  }) => {
    const owner = await signUp(request, "Оператор", `Репетиция ${randomUUID()}`);
    const me = await call(request, "auth/me", undefined);
    const context = await browser.newContext({
      baseURL: adminOrigin,
      ignoreHTTPSErrors: true,
      httpCredentials,
    });
    try {
      const authorized = await context.request.get(protectedPath);
      expect(authorized.status()).toBe(200);
      const denied = await request.get(adminOrigin + protectedPath);
      expect(denied.status()).toBe(401);
      for (const host of ["e2e.test", "app.e2e.test", "clients.e2e.test"]) {
        expect((await request.get(`https://${host}${protectedPath}`)).status()).toBe(404);
      }

      const page = await context.newPage();
      const entry = await page.goto("/");
      expect(entry?.headers()["content-security-policy"]).toBe("frame-ancestors 'none'");
      await expect(page.getByRole("heading", { name: "Организации" })).toBeVisible();
      const search = page.getByRole("searchbox");
      await search.fill("несуществующая организация");
      await page.getByRole("button", { name: "Найти" }).click();
      await expect(page.getByText("Организации не найдены.")).toBeVisible();
      await search.fill(owner.email);
      await page.getByRole("button", { name: "Найти" }).click();
      const orgs = await context.request.get("/api/platform-admin/organizations", {
        params: { q: owner.email },
      });
      const [org] = foundOrgs.parse(await orgs.json());
      if (org === undefined) {
        throw new Error("Организация не найдена");
      }
      await page.getByRole("link", { name: owner.companyName }).click();
      await changeBalance(page, org.id, false);
      await changeBalance(page, org.id, true);
      const confirmationHeaders = await context.request.get("/");
      expect(confirmationHeaders.headers()["content-security-policy"]).toBe(
        "frame-ancestors 'none'",
      );
      const embedding = await context.newPage();
      await embedding.goto("https://app.e2e.test/");
      await embedding.route(`${adminOrigin}/**`, async (route) => {
        await route.fulfill({ response: confirmationHeaders });
      });
      await embedding.setContent(`<iframe src="${adminOrigin}/#org/${org.id}"></iframe>`);
      await expect
        .poll(() => embedding.frames().some((frame) => frame.url().startsWith("chrome-error:")))
        .toBe(true);
      await embedding.close();
      await page.getByRole("link", { name: "К организациям" }).click();
      await search.fill("несуществующая организация");
      await page.getByRole("button", { name: "Найти" }).click();
      await expect(page.getByText("Организации не найдены.")).toBeVisible();
      await page.getByRole("link", { name: /С отрицательным балансом/ }).click();
      await expect(search).toHaveValue("");
      await page.getByRole("link", { name: owner.companyName }).click();

      await page.getByRole("button", { name: "Наполнить организацию" }).click();
      await page.getByRole("button", { name: "Подтвердить", exact: true }).click();
      for (const label of ["Клиенты", "Группы", "Занятия", "Продажи"]) {
        await expect(page.getByRole("status")).toContainText(label, { timeout: 45_000 });
      }
      await page.getByRole("button", { name: "Наполнить организацию" }).click();
      await page.getByRole("button", { name: "Подтвердить", exact: true }).click();
      await expect(page.getByRole("alert")).toBeVisible();

      await page.getByRole("link", { name: "Сброс пароля" }).click();
      await page.getByLabel("Точный логин").fill(owner.email);
      await page.getByRole("button", { name: "Найти" }).click();
      const password = `Changed-${randomUUID()}`;
      await page.getByLabel("Новый пароль", { exact: true }).fill(password);
      await page.getByLabel("Повторите пароль").fill("не совпадает");
      await page.getByRole("button", { name: "Подтвердить" }).click();
      await expect(page.getByRole("alert")).toContainText("Пароли не совпадают");
      await page.getByLabel("Повторите пароль").fill(password);
      await page.getByRole("button", { name: "Подтвердить" }).click();
      await expect(page.getByRole("status")).toContainText("Пароль изменён");
      expect((await request.get("/api/auth/me")).status()).toBe(200);
      const fresh = await playwright.request.newContext({
        baseURL: "https://app.e2e.test",
        ignoreHTTPSErrors: true,
      });
      try {
        const oldLogin = await fresh.post("/api/auth/login", {
          data: { username: owner.email, branchId: me.currentBranch.id, password: owner.password },
        });
        expect(oldLogin.status()).toBe(400);
        expect(await oldLogin.json()).toMatchObject({ code: "USER_NOT_FOUND" });
        expect(
          (
            await fresh.post("/api/auth/login", {
              data: { username: owner.email, branchId: me.currentBranch.id, password },
            })
          ).status(),
        ).toBe(200);
      } finally {
        await fresh.dispose();
      }

      const eventId = await insertFailedAdminEvent(org.id);
      await page.getByRole("link", { name: "Повтор событий" }).click();
      await page.getByLabel("Область повтора").selectOption("EVENT");
      await page.getByLabel("UUID события").fill(eventId);
      await page.getByLabel("UUID организации (необязательно)").fill(org.id);
      await page.getByRole("button", { name: "Предпросмотр" }).click();
      await page.getByRole("button", { name: "Отмена" }).click();
      await page.getByRole("button", { name: "Предпросмотр" }).click();
      await expect(page.getByText("Неуспешные события")).toBeVisible();
      await page.getByRole("button", { name: "Подтвердить" }).click();
      await expect(page.getByRole("status")).toContainText("Возвращено в очередь1");

      const forged = await context.request.post(
        `/api/platform-admin/balance/credit?orgId=${org.id}`,
        {
          headers: { Origin: "https://app.e2e.test", "X-Platform-Operator": "forged" },
          data: {},
        },
      );
      expect(forged.status()).toBe(403);
      await page.getByRole("link", { name: "Журнал операций" }).click();
      await page.getByLabel("Оператор", { exact: true }).fill(httpCredentials.username);
      await page.getByLabel("UUID организации", { exact: true }).fill(org.id);
      await page.locator('select[name="action"]').selectOption("CREDIT");
      await page.getByRole("button", { name: "Применить" }).click();
      await expect(page.getByText("ORIGIN_DENIED")).toBeVisible();
      await expect(page.getByText("forged")).toHaveCount(0);
      await page.getByLabel("UUID организации", { exact: true }).fill("");
      await page.getByLabel("Логин или UUID пользователя").fill(owner.email);
      await page.locator('select[name="action"]').selectOption("RESET_PASSWORD");
      await page.getByRole("button", { name: "Применить" }).click();
      await expect(page.getByRole("row").filter({ hasText: owner.email })).toHaveCount(1);

      const audit = await context.request.get("/api/platform-admin/audit", {
        params: { operator: httpCredentials.username },
      });
      const auditText = await audit.text();
      expect(auditText).not.toContain(password);
      const rows = auditResult.parse(JSON.parse(auditText));
      expect(rows.every((row) => row.operator === httpCredentials.username)).toBe(true);
      expect(new Set(rows.filter((row) => row.succeeded).map((row) => row.action))).toEqual(
        new Set(["CREDIT", "DEBIT", "SEED", "RESET_PASSWORD", "RETRY_FAILED"]),
      );
    } finally {
      await context.close();
    }
  });
}
