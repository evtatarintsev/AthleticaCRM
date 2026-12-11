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
  const maxBatches = 10;
  for (let batch = 1; batch <= maxBatches; batch += 1) {
    const response = await request.post("/api/test/drain", { headers: HEADERS });
    if (response.status() === 200) {
      return;
    }
    const body = await response.text();
    if (response.status() !== 400 || !body.includes('"TEST_DRAIN_LIMIT"') || batch === maxBatches) {
      throw new Error(`drain: HTTP ${String(response.status())}, batch ${String(batch)}: ${body}`);
    }
  }
}

/**
 * Переводит бизнес-часы стенда на момент [iso] (ISO-8601, например `2027-02-01T09:00:00Z`); дальше время
 * идёт от него. Назад нельзя: момент раньше текущего отклоняется. Сроки токенов и сессий остаются на
 * системном времени, поэтому вход не слетает.
 */
export async function setClock(request: APIRequestContext, iso: string): Promise<void> {
  const response = await request.post("/api/test/clock", { headers: HEADERS, data: { now: iso } });
  expect(response.status(), `setClock(${iso}): ${await response.text()}`).toBe(200);
}

/** Фоновые задачи, которые запускает {@link runJob}. */
export type Job = "memberships" | "overdue-journals" | "schedule-sync";

/**
 * Синхронно выполняет один проход фоновой задачи [job], как по расписанию. На стенде с хуками
 * периодические задачи сами не запускаются: время им задаёт тест через {@link setClock}.
 */
export async function runJob(request: APIRequestContext, job: Job): Promise<void> {
  const response = await request.post("/api/test/jobs/run", { headers: HEADERS, data: { job } });
  expect(response.status(), `runJob(${job}): ${await response.text()}`).toBe(200);
}

/**
 * Вызывает тестовый хук [path] с телом [data] и возвращает HTTP-статус, не проверяя его:
 * для негативов самих хуков (время назад, неизвестная задача).
 */
export async function hookStatus(
  request: APIRequestContext,
  path: "clock" | "jobs/run",
  data: unknown,
): Promise<number> {
  return (await request.post(`/api/test/${path}`, { headers: HEADERS, data })).status();
}
