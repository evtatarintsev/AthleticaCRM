import type { APIRequestContext } from "@playwright/test";
import { call, callError } from "../../support/api";
import { otherOrganization } from "../../support/actors";
import { expect, scenario } from "../../support/fixtures";
import { runJob } from "../../support/hooks";
import { snap } from "../../support/snap";
import { attend, clientInGroup, sessionOn, setDate } from "./helpers";

/** Системные задачи «Закрыть журнал» организации [request] в порядке списка. */
async function journalTasks(request: APIRequestContext) {
  const { tasks } = await call(request, "tasks/list", {});
  return tasks.filter((task) => task.clientId === null);
}

scenario("T10 просроченный журнал получает задачу «Закрыть журнал»", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  const settings = await call(request, "org/attendance-control", undefined);
  snap("настройки по умолчанию", settings);
  snap(
    "окно короче 15 минут",
    await callError(request, "org/attendance-control/update", {
      overdueTaskEnabled: true,
      overdueTaskDelayMinutes: 5,
    }),
  );
  await call(request, "org/attendance-control/update", {
    overdueTaskEnabled: true,
    overdueTaskDelayMinutes: 60,
  });

  await setDate(request, "2041-06-01");
  await sessionOn(request, groupId, "2041-06-01", "00:00:00");
  await setDate(request, "2041-06-05");
  const closedInTime = await sessionOn(request, groupId, "2041-06-05", "00:00:00");
  await sessionOn(request, groupId, "2041-06-05", "00:10:00");
  await sessionOn(request, groupId, "2041-06-05", "11:30:00");
  await attend(request, closedInTime, clientId);

  await runJob(request, "overdue-journals");
  const tasks = await journalTasks(request);
  expect(tasks).toHaveLength(1);
  snap("задачи после прохода", tasks);

  await runJob(request, "overdue-journals");
  expect(await journalTasks(request)).toHaveLength(1);

  const detail = await call(request, "tasks/detail", { taskId: tasks[0]?.id ?? "" });
  snap("задача", detail);

  const stranger = await otherOrganization();
  expect(await journalTasks(stranger.api)).toEqual([]);
});

scenario("T10 выключенный контроль журналов задач не создаёт", async ({ request }) => {
  const { groupId } = await clientInGroup(request);
  await call(request, "org/attendance-control/update", {
    overdueTaskEnabled: false,
    overdueTaskDelayMinutes: 60,
  });
  await setDate(request, "2041-09-01");
  await sessionOn(request, groupId, "2041-09-01", "00:00:00");
  await runJob(request, "overdue-journals");
  expect(await journalTasks(request)).toEqual([]);
});
