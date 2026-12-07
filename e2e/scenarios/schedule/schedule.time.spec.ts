import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { anonymous, employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createDiscipline, createEmployee, createGroup } from "../../support/data";
import { expect, scenario, uniqueEmail } from "../../support/fixtures";
import { runJob } from "../../support/hooks";
import { snap } from "../../support/snap";
import { clientInGroup, sessionOn, setDate } from "../time/helpers";

/*
 * Годы сценариев расписания — 2034…2036: файл идёт в проекте `time` после посещаемости
 * и до `scenarios/time/` (распределение годов — в `scenarios/time/helpers.ts`).
 */

/** Первый зал организации. */
async function firstHall(request: APIRequestContext): Promise<string> {
  const { halls } = await call(request, "halls/list", undefined);
  return halls[0]?.id ?? "";
}

/** Слот расписания по дню [dayOfWeek] с [startAt] до [endAt] в зале [hallId]. */
function slot(
  dayOfWeek: "MONDAY" | "WEDNESDAY" | "FRIDAY",
  startAt: string,
  endAt: string,
  hallId: string,
) {
  return { dayOfWeek, startAt, endAt, hallId };
}

/** Даты и статусы занятий группы [groupId] за [from]..[to]. */
async function datesOf(request: APIRequestContext, groupId: string, from: string, to: string) {
  const { sessions } = await call(request, "groups/sessions", { groupId, from, to });
  return sessions.map((s) => `${s.date} ${s.startTime} ${s.status}`);
}

scenario("S02 расписание группы порождает занятия и уведомляет", async ({ request, owner }) => {
  await setDate(request, "2034-01-02");
  const hallId = await firstHall(request);
  const groupId = await createGroup(request, "Взрослые");
  const coach = await employee(owner, "Тренер");

  const detail = await call(request, "groups/set-schedule", {
    groupId,
    slots: [
      slot("MONDAY", "18:00:00", "19:00:00", hallId),
      slot("WEDNESDAY", "18:00:00", "19:00:00", hallId),
    ],
  });
  snap("расписание", detail);
  snap(
    "занятия на две недели",
    await call(request, "groups/sessions", { groupId, from: "2034-01-01", to: "2034-01-14" }),
  );
  expect(await datesOf(request, groupId, "2034-01-01", "2034-01-14")).toEqual([
    "2034-01-02 18:00 SCHEDULED",
    "2034-01-04 18:00 SCHEDULED",
    "2034-01-09 18:00 SCHEDULED",
    "2034-01-11 18:00 SCHEDULED",
  ]);
  const { notifications } = await call(coach.api, "notifications", {});
  snap("уведомление тренеру", notifications);
  expect(notifications).toHaveLength(1);

  const changed = await call(request, "groups/set-schedule", {
    groupId,
    effectiveFrom: "2034-01-09",
    slots: [slot("FRIDAY", "10:00:00", "11:00:00", hallId)],
  });
  snap("с даты изменения", changed);
  expect(await datesOf(request, groupId, "2034-01-01", "2034-01-21")).toEqual([
    "2034-01-02 18:00 SCHEDULED",
    "2034-01-04 18:00 SCHEDULED",
    "2034-01-13 10:00 SCHEDULED",
    "2034-01-20 10:00 SCHEDULED",
  ]);

  snap(
    "повтор слота",
    await callError(request, "groups/set-schedule", {
      groupId,
      slots: [
        slot("MONDAY", "18:00:00", "19:00:00", hallId),
        slot("MONDAY", "18:00:00", "19:00:00", hallId),
      ],
    }),
  );
  snap(
    "конец раньше начала",
    await callError(request, "groups/set-schedule", {
      groupId,
      slots: [slot("MONDAY", "19:00:00", "18:00:00", hallId)],
    }),
  );
  snap(
    "с даты в прошлом",
    await callError(request, "groups/set-schedule", {
      groupId,
      effectiveFrom: "2034-01-01",
      slots: [],
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "зал другой организации",
    await callError(request, "groups/set-schedule", {
      groupId,
      slots: [slot("MONDAY", "18:00:00", "19:00:00", await firstHall(stranger.api))],
    }),
  );
  expect(await datesOf(request, groupId, "2034-01-09", "2034-01-21")).toEqual([
    "2034-01-13 10:00 SCHEDULED",
    "2034-01-20 10:00 SCHEDULED",
  ]);
});

scenario("S03 S06 разовое занятие и его преподаватели", async ({ request }) => {
  await setDate(request, "2034-06-05");
  const hallId = await firstHall(request);
  const groupId = await createGroup(request, "Взрослые");
  const coach = await createEmployee(request, "Тренер", uniqueEmail("coach"));
  const substitute = await createEmployee(request, "Замена", uniqueEmail("substitute"));
  const id = uuidv7();
  const created = await call(request, "sessions/create", {
    id,
    groupId,
    date: "2034-06-06",
    startTime: "10:00:00",
    endTime: "11:30:00",
    hallId,
    employeeIds: [coach],
    notes: "Открытое занятие",
  });
  snap("создано", created);
  expect(await call(request, "sessions/detail", { id })).toEqual(created);
  snap(
    "занятия группы",
    await call(request, "groups/sessions", { groupId, from: "2034-06-01", to: "2034-06-30" }),
  );

  const replaced = await call(request, "sessions/set-employees", {
    sessionId: id,
    employeeIds: [substitute],
  });
  snap("замена преподавателя", replaced);
  expect(replaced.employeeIds).toEqual([substitute]);
  expect(replaced.isEmployeeAssignmentOverridden).toBe(true);

  const session = { groupId, date: "2034-06-06", hallId, employeeIds: [] };
  snap(
    "конец раньше начала",
    await callError(request, "sessions/create", {
      ...session,
      id: uuidv7(),
      startTime: "11:00:00",
      endTime: "10:00:00",
    }),
  );
  snap(
    "тот же id",
    await callError(request, "sessions/create", {
      ...session,
      id,
      startTime: "12:00:00",
      endTime: "13:00:00",
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "зал другой организации",
    await callError(request, "sessions/create", {
      ...session,
      id: uuidv7(),
      startTime: "12:00:00",
      endTime: "13:00:00",
      hallId: await firstHall(stranger.api),
    }),
  );
  const foreignCoach = await createEmployee(stranger.api, "Чужой", uniqueEmail("foreign"));
  snap(
    "преподаватель другой организации",
    await callError(request, "sessions/set-employees", {
      sessionId: id,
      employeeIds: [foreignCoach],
    }),
  );
  snap("занятие другой организации", await callError(stranger.api, "sessions/detail", { id }));
  await call(request, "sessions/{id}/cancel", undefined, { id });
  snap(
    "преподаватели отменённого",
    await callError(request, "sessions/set-employees", { sessionId: id, employeeIds: [coach] }),
  );
  expect((await call(request, "sessions/detail", { id })).employeeIds).toEqual([substitute]);
});

scenario("S04 S05 перенос и отмена занятия", async ({ request }) => {
  await setDate(request, "2035-01-01");
  const hallId = await firstHall(request);
  const { groupId, clientId } = await clientInGroup(request);
  await call(request, "groups/set-schedule", {
    groupId,
    slots: [
      slot("MONDAY", "18:00:00", "19:00:00", hallId),
      slot("WEDNESDAY", "18:00:00", "19:00:00", hallId),
    ],
  });
  const { sessions } = await call(request, "groups/sessions", {
    groupId,
    from: "2035-01-08",
    to: "2035-01-10",
  });
  const [monday, wednesday] = sessions.map((s) => s.id);
  if (monday === undefined || wednesday === undefined) {
    throw new Error("Нет занятий по расписанию");
  }

  const moved = await call(
    request,
    "sessions/{id}/reschedule",
    { newDate: "2035-01-09", newStartTime: "19:00:00", newEndTime: "20:00:00", newHallId: hallId },
    { id: monday },
  );
  snap("перенесено", moved);
  expect([moved.date, moved.startTime, moved.isRescheduled]).toEqual(["2035-01-09", "19:00", true]);
  await call(request, "sessions/{id}/cancel", undefined, { id: wednesday });
  const week = await call(request, "groups/sessions", {
    groupId,
    from: "2035-01-08",
    to: "2035-01-14",
  });
  snap("неделя после переноса и отмены", week);
  expect(week.sessions.map((s) => [s.date, s.status, s.rescheduledFrom])).toEqual([
    ["2035-01-09", "SCHEDULED", "2035-01-08"],
    ["2035-01-10", "CANCELLED", null],
  ]);

  snap(
    "перенос отменённого",
    await callError(
      request,
      "sessions/{id}/reschedule",
      {
        newDate: "2035-01-11",
        newStartTime: "18:00:00",
        newEndTime: "19:00:00",
        newHallId: hallId,
      },
      { id: wednesday },
    ),
  );
  snap(
    "повторная отмена",
    await callError(request, "sessions/{id}/cancel", undefined, { id: wednesday }),
  );
  const done = await sessionOn(request, groupId, "2035-01-01");
  await call(request, "sessions/journal/mark", { sessionId: done, clientId, presence: "PRESENT" });
  await call(request, "sessions/complete", { sessionId: done });
  snap(
    "отмена проведённого",
    await callError(request, "sessions/{id}/cancel", undefined, { id: done }),
  );
  snap(
    "перенос с концом раньше начала",
    await callError(
      request,
      "sessions/{id}/reschedule",
      {
        newDate: "2035-01-09",
        newStartTime: "20:00:00",
        newEndTime: "19:00:00",
        newHallId: hallId,
      },
      { id: monday },
    ),
  );
  const stranger = await otherOrganization();
  snap(
    "отмена занятия другой организации",
    await callError(stranger.api, "sessions/{id}/cancel", undefined, { id: monday }),
  );
  expect((await call(request, "sessions/detail", { id: monday })).status).toBe("SCHEDULED");
});

scenario("S08 сетка расписания с фильтрами", async ({ request }) => {
  await setDate(request, "2035-06-04");
  const main = await firstHall(request);
  const small = uuidv7();
  await call(request, "halls/create", { id: small, name: "Малый" });
  const yoga = await createDiscipline(request, "Йога");
  const coach = await createEmployee(request, "Тренер", uniqueEmail("coach"));
  const morning = uuidv7();
  await call(request, "groups/create", {
    id: morning,
    name: "Утро",
    disciplineIds: [yoga],
    employeeIds: [coach],
  });
  const evening = await createGroup(request, "Вечер");
  await call(request, "groups/set-schedule", {
    groupId: morning,
    slots: [slot("MONDAY", "09:00:00", "10:00:00", main)],
  });
  await call(request, "groups/set-schedule", {
    groupId: evening,
    slots: [slot("WEDNESDAY", "19:00:00", "20:00:00", small)],
  });

  const week = { from: "2035-06-04", to: "2035-06-10" };
  snap("неделя", await call(request, "schedule/list", week));
  const names = async (filter: object) =>
    (await call(request, "schedule/list", { ...week, ...filter })).sessions.map(
      (s) => `${s.date} ${s.group.name}`,
    );
  expect(await names({ hallIds: [small] })).toEqual(["2035-06-06 Вечер"]);
  expect(await names({ disciplineIds: [yoga] })).toEqual(["2035-06-04 Утро"]);
  expect(await names({ employeeIds: [coach] })).toEqual(["2035-06-04 Утро"]);
  expect(await names({ groupIds: [evening, morning] })).toEqual([
    "2035-06-04 Утро",
    "2035-06-06 Вечер",
  ]);
  const stranger = await otherOrganization();
  expect((await call(stranger.api, "schedule/list", week)).sessions).toEqual([]);
});

scenario("S10 публичное расписание по ключу виджета", async ({ request }) => {
  await setDate(request, "2036-01-07");
  const hallId = await firstHall(request);
  const yoga = await createDiscipline(request, "Йога");
  const coach = await createEmployee(request, "Тренер", uniqueEmail("coach"));
  const shown = uuidv7();
  await call(request, "groups/create", {
    id: shown,
    name: "Утро",
    disciplineIds: [yoga],
    employeeIds: [coach],
  });
  const hidden = uuidv7();
  await call(request, "groups/create", { id: hidden, name: "Скрытая", shownInWidgets: false });
  const excluded = await createGroup(request, "Исключённая");
  for (const groupId of [shown, hidden, excluded]) {
    await call(request, "groups/set-schedule", {
      groupId,
      slots: [slot("WEDNESDAY", "09:00:00", "10:00:00", hallId)],
    });
  }
  const id = uuidv7();
  const widget = await call(request, "schedule-widgets/create", {
    id,
    name: "Сайт",
    horizon: 7,
    showCoaches: true,
    excludedGroupIds: [excluded],
  });
  const { sessions } = await call(request, "groups/sessions", {
    groupId: shown,
    from: "2036-01-09",
    to: "2036-01-09",
  });
  await call(request, "sessions/{id}/cancel", undefined, { id: sessions[0]?.id ?? "" });

  const page = await call(request, "public/schedule-widget", { key: widget.publicKey });
  snap("публичное расписание", page);
  expect([page.periodStart, page.periodEnd]).toEqual(["2036-01-07", "2036-01-14"]);
  expect(page.sessions.map((s) => [s.date, s.groupName, s.cancelled])).toEqual([
    ["2036-01-09", "Утро", true],
  ]);
  const visitor = await anonymous();
  const params = { key: widget.publicKey };
  const visit = await visitor.get("/api/public/schedule-widget", { params });
  expect(visit.status()).toBe(200);
  expect(visit.headers()["cache-control"]).toBe("public, max-age=60");
  const signedIn = await request.get("/api/public/schedule-widget", { params });
  expect(await visit.json()).toEqual(await signedIn.json());
  expect(await callError(visitor, "public/schedule-widget", { key: "nope" })).toEqual({
    status: 400,
    contentType: "application/json",
    code: "WIDGET_UNAVAILABLE",
  });
  await visitor.dispose();
  const beyond = await call(request, "public/schedule-widget", {
    key: widget.publicKey,
    from: "2036-01-14",
    to: "2036-01-20",
  });
  snap("период за горизонтом обрезан", beyond);
  expect(beyond.sessions).toEqual([]);

  await call(request, "schedule-widgets/edit", {
    id,
    name: "Сайт",
    enabled: false,
    horizon: 7,
    showCoaches: true,
    showHall: true,
    showDisciplines: true,
    excludedGroupIds: [],
  });
  snap(
    "выключенный виджет",
    await callError(request, "public/schedule-widget", { key: widget.publicKey }),
  );
  snap("неверный ключ", await callError(request, "public/schedule-widget", { key: "nope" }));
});

scenario("S11 синхронизация продлевает расписание и сохраняет отметки", async ({ request }) => {
  await setDate(request, "2036-03-03");
  const hallId = await firstHall(request);
  const { groupId, clientId } = await clientInGroup(request);
  await call(request, "groups/set-schedule", {
    groupId,
    slots: [slot("MONDAY", "09:00:00", "10:00:00", hallId)],
  });
  const first = await call(request, "groups/sessions", {
    groupId,
    from: "2036-03-03",
    to: "2036-03-03",
  });
  const sessionId = first.sessions[0]?.id ?? "";
  await call(request, "sessions/journal/mark", { sessionId, clientId, presence: "PRESENT" });
  await call(request, "sessions/complete", { sessionId });
  expect(await datesOf(request, groupId, "2036-06-04", "2036-07-01")).toEqual([]);

  await setDate(request, "2036-04-01");
  await runJob(request, "schedule-sync");
  expect(await datesOf(request, groupId, "2036-06-04", "2036-07-01")).toEqual([
    "2036-06-09 09:00 SCHEDULED",
    "2036-06-16 09:00 SCHEDULED",
    "2036-06-23 09:00 SCHEDULED",
    "2036-06-30 09:00 SCHEDULED",
  ]);
  const kept = await call(request, "groups/sessions", {
    groupId,
    from: "2036-03-03",
    to: "2036-03-10",
  });
  snap("отметки после синхронизации", kept);
  expect(kept.sessions.map((s) => [s.id, s.status, s.attendance])).toEqual([
    [sessionId, "COMPLETED", { present: 1, total: 1 }],
    [kept.sessions[1]?.id, "SCHEDULED", null],
  ]);

  const stranger = await otherOrganization();
  snap(
    "расписание группы другой организации",
    await callError(stranger.api, "groups/set-schedule", { groupId, slots: [] }),
  );
  expect(await datesOf(request, groupId, "2036-06-04", "2036-07-01")).toHaveLength(4);
});
