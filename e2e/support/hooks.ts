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

/**
 * Переводит бизнес-часы стенда на момент [iso] (ISO-8601, например `2027-02-01T09:00:00Z`); дальше время
 * идёт от него. Назад нельзя: момент раньше текущего отклоняется. Сроки токенов и сессий остаются на
 * системном времени, поэтому вход не слетает.
 *
 * Пока API обслуживают Kotlin и Rust (openspec `rust-server-migration`, design D13), время ставится обоим:
 * Rust-хук стенд публикует как `/api/test/rs/clock`. Отказ любого — падение, чтобы часы не разошлись молча.
 */
export async function setClock(request: APIRequestContext, iso: string): Promise<void> {
  for (const path of ["/api/test/clock", "/api/test/rs/clock"]) {
    const response = await request.post(path, { headers: HEADERS, data: { now: iso } });
    expect(response.status(), `setClock(${iso}) ${path}: ${await response.text()}`).toBe(200);
  }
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
  path: "clock" | "rs/clock" | "jobs/run",
  data: unknown,
): Promise<number> {
  return (await request.post(`/api/test/${path}`, { headers: HEADERS, data })).status();
}
