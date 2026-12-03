import { expect, type APIRequestContext } from "@playwright/test";

/**
 * Тестовые хуки стенда (`/api/test/…`, спека `e2e-test-hooks`): маршруты вне спеки API,
 * доступные только с токеном из `stand/e2e.env`.
 */
const HEADERS = { "X-Test-Hooks-Token": process.env["E2E_TEST_HOOKS_TOKEN"] ?? "" };

/**
 * Синхронно дожимает отложенные эффекты: доменные события, письма и доставки в каналы.
 * После неё письмо уже лежит в Mailpit, а вызов провайдера — в журнале заглушки.
 */
export async function drain(request: APIRequestContext): Promise<void> {
  const response = await request.post("/api/test/drain", { headers: HEADERS });
  expect(response.status(), `drain: ${await response.text()}`).toBe(200);
}
