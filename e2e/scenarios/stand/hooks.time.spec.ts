import { call } from "../../support/api";
import { createClient } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { hookStatus, runJob, setClock } from "../../support/hooks";

/*
 * Год хуков стенда — 2037: файл идёт в проекте `time` после schedule (2034…2036) и до time (2040…),
 * см. `scenarios/time/helpers.ts`.
 */

scenario("H02 setClock двигает «сейчас» сервера только вперёд", async ({ request }) => {
  await setClock(request, "2037-01-01T09:00:00Z");
  const clientId = await createClient(request, "Часы");
  const { notes } = await call(request, "clients/notes/add", { clientId, text: "Метка времени" });
  expect(notes[0]?.createdAt.slice(0, 16)).toBe("2037-01-01T09:00");

  expect(await hookStatus(request, "clock", { now: "2036-12-31T09:00:00Z" })).not.toBe(200);
  expect(await hookStatus(request, "rs/clock", { now: "2036-12-31T09:00:00Z" })).not.toBe(200);
  const later = await call(request, "clients/notes/add", { clientId, text: "После отказа" });
  expect(later.notes.every((n) => n.createdAt.startsWith("2037-01-01"))).toBe(true);
});

// эффект прохода задач проверяют S11 (schedule-sync), T-сценарии абонементов и журналов; здесь — контракт хука
scenario("H03 runJob принимает известные задачи и отклоняет неизвестную", async ({ request }) => {
  await setClock(request, "2037-01-02T09:00:00Z");
  await runJob(request, "memberships");
  await runJob(request, "overdue-journals");
  await runJob(request, "schedule-sync");
  expect(await hookStatus(request, "jobs/run", { job: "nope" })).not.toBe(200);
});
