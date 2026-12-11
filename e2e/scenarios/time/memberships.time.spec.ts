import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createTariff, rub } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain, runJob } from "../../support/hooks";
import { snap } from "../../support/snap";
import { attend, clientInGroup, issue, membership, sessionOn, setDate, stateOf } from "./helpers";

/** Абонементы клиента [clientId] и их история: снимок вместе с историей каждого. */
async function withHistory(request: APIRequestContext, clientId: string, membershipId: string) {
  const { entries } = await call(request, "memberships/history", { membershipId });
  return { membership: await membership(request, clientId, membershipId), history: entries };
}

scenario(
  "T01 активация: сразу, с даты и по крайней дате первого посещения",
  async ({ request }) => {
    const { groupId, clientId } = await clientInGroup(request);
    await setDate(request, "2043-01-20");
    const immediate = await issue(request, clientId, groupId);
    const onDate = await issue(request, clientId, groupId, {
      activationMode: "ON_DATE",
      activateOn: "2043-01-31",
    });
    const onVisit = await issue(request, clientId, groupId, {
      activationMode: "ON_FIRST_VISIT",
      activationDeadline: "2043-02-05",
    });

    expect(await stateOf(request, clientId, immediate)).toMatchObject({
      type: "active",
      startDate: "2043-01-20",
      endDate: "2043-02-19",
    });
    expect(await stateOf(request, clientId, onDate)).toEqual({
      type: "inactive",
      activateOn: "2043-01-31",
    });
    snap("после выдачи", (await call(request, "memberships/list", { clientId })).memberships);

    await setDate(request, "2043-01-30");
    await runJob(request, "memberships");
    expect((await stateOf(request, clientId, onDate)).type).toBe("inactive");

    await setDate(request, "2043-01-31");
    await runJob(request, "memberships");
    expect(await stateOf(request, clientId, onDate)).toMatchObject({
      type: "active",
      startDate: "2043-01-31",
      endDate: "2043-02-28",
    });
    expect((await stateOf(request, clientId, onVisit)).type).toBe("inactive");

    await setDate(request, "2043-02-05");
    await runJob(request, "memberships");
    expect(await stateOf(request, clientId, onVisit)).toMatchObject({
      type: "active",
      startDate: "2043-02-05",
      endDate: "2043-03-04",
    });
    snap("с даты", await withHistory(request, clientId, onDate));
    snap("по крайней дате", await withHistory(request, clientId, onVisit));

    snap(
      "крайняя дата раньше выдачи",
      await callError(request, "memberships/issue", {
        id: uuidv7(),
        clientId,
        tariffPlanId: null,
        name: "Месяц",
        sessions: 8,
        groupIds: [groupId],
        durationValue: 1,
        durationUnit: "MONTHS",
        price: rub(3000),
        activationMode: "ON_FIRST_VISIT",
        activationDeadline: "2043-02-04",
        closeMode: "MANUAL",
      }),
    );
    const stranger = await otherOrganization();
    const foreignTariff = await createTariff(stranger.api, "Чужой тариф", 1000);
    snap(
      "тариф другой организации",
      await callError(request, "memberships/issue", {
        id: uuidv7(),
        clientId,
        tariffPlanId: foreignTariff,
        name: "Месяц",
        sessions: 8,
        groupIds: [groupId],
        durationValue: 1,
        durationUnit: "MONTHS",
        price: rub(3000),
        activationMode: "IMMEDIATE",
        closeMode: "MANUAL",
      }),
    );
    expect((await call(request, "memberships/list", { clientId })).memberships).toHaveLength(3);
  },
);

scenario(
  "T02 окончание срока: последний день 29 февраля, закрытие 1 марта",
  async ({ request }) => {
    const { groupId, clientId } = await clientInGroup(request);
    await setDate(request, "2044-01-30");
    const id = await issue(request, clientId, groupId, { sessions: 1 });
    expect(await stateOf(request, clientId, id)).toMatchObject({ endDate: "2044-02-29" });

    await setDate(request, "2044-02-29");
    await runJob(request, "memberships");
    const lastDay = await stateOf(request, clientId, id);
    expect(lastDay).toMatchObject({ type: "active", termPosition: "IN_TERM", closePending: false });
    await attend(request, await sessionOn(request, groupId, "2044-02-29"), clientId);
    expect((await call(request, "notifications", {})).notifications).toHaveLength(1);

    await setDate(request, "2044-03-01");
    const expired = await stateOf(request, clientId, id);
    expect(expired).toMatchObject({ type: "active", termPosition: "EXPIRED", closePending: true });
    snap("истёк до прохода", expired);

    await runJob(request, "memberships");
    await drain(request);
    const closed = await stateOf(request, clientId, id);
    expect(closed).toEqual({
      type: "closed",
      startDate: "2044-01-30",
      endDate: "2044-02-29",
      closedOn: "2044-03-01",
      reason: "BUSINESS_PROCESS",
    });
    const { entries } = await call(request, "memberships/history", { membershipId: id });
    expect(entries).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          actorId: null,
          event: expect.objectContaining({ type: "closed", reason: "BUSINESS_PROCESS" }),
        }),
      ]),
    );
    const { notifications } = await call(request, "notifications", {});
    expect(notifications).toHaveLength(1);
    snap(
      "продление закрытого",
      await callError(request, "memberships/extend", {
        membershipId: id,
        endDate: "2044-03-31",
        reason: "Болел",
      }),
    );
  },
);

scenario("T03 заморозка и разморозка сдвигают срок", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2045-03-01");
  const id = await issue(request, clientId, groupId);
  expect(await stateOf(request, clientId, id)).toMatchObject({ endDate: "2045-03-31" });

  await setDate(request, "2045-03-05");
  snap(
    "заморозка в прошлом",
    await callError(request, "memberships/freeze", {
      membershipId: id,
      startDate: "2045-03-04",
      endDate: "2045-03-06",
      reason: "Болезнь",
    }),
  );
  snap(
    "конец раньше начала",
    await callError(request, "memberships/freeze", {
      membershipId: id,
      startDate: "2045-03-10",
      endDate: "2045-03-09",
      reason: "Болезнь",
    }),
  );
  await call(request, "memberships/freeze", {
    membershipId: id,
    startDate: "2045-03-10",
    endDate: "2045-03-14",
    reason: "Болезнь",
  });
  const scheduled = await stateOf(request, clientId, id);
  expect(scheduled).toMatchObject({ endDate: "2045-04-05", freeze: { status: "SCHEDULED" } });
  snap("запланирована", scheduled);
  snap(
    "вторая заморозка поверх первой",
    await callError(request, "memberships/freeze", {
      membershipId: id,
      startDate: "2045-03-20",
      endDate: "2045-03-21",
      reason: "Отпуск",
    }),
  );

  await setDate(request, "2045-03-12");
  expect(await stateOf(request, clientId, id)).toMatchObject({ freeze: { status: "ACTIVE" } });
  await call(request, "memberships/unfreeze", { membershipId: id });
  expect(await stateOf(request, clientId, id)).toMatchObject({
    endDate: "2045-04-02",
    freeze: null,
  });
  snap("после разморозки", await withHistory(request, clientId, id));
  snap(
    "разморозка без заморозки",
    await callError(request, "memberships/unfreeze", { membershipId: id }),
  );

  await setDate(request, "2045-04-03");
  snap(
    "заморозка истёкшего",
    await callError(request, "memberships/freeze", {
      membershipId: id,
      startDate: "2045-04-03",
      endDate: "2045-04-05",
      reason: "Болезнь",
    }),
  );
});

scenario("T04 продление меняет дату окончания", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2046-01-10");
  const id = await issue(request, clientId, groupId);
  expect(await stateOf(request, clientId, id)).toMatchObject({ endDate: "2046-02-09" });

  snap(
    "продление раньше окончания",
    await callError(request, "memberships/extend", {
      membershipId: id,
      endDate: "2046-02-01",
      reason: "Перенос",
    }),
  );
  await call(request, "memberships/extend", {
    membershipId: id,
    endDate: "2046-02-28",
    reason: "Перенос",
  });
  expect(await stateOf(request, clientId, id)).toMatchObject({
    startDate: "2046-01-10",
    endDate: "2046-02-28",
  });
  snap("продлён", await withHistory(request, clientId, id));

  await call(request, "memberships/close", { membershipId: id });
  snap(
    "продление закрытого",
    await callError(request, "memberships/extend", {
      membershipId: id,
      endDate: "2046-03-31",
      reason: "Перенос",
    }),
  );
});

scenario("T05 «заканчивается» по дате и по занятиям в списках", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2047-04-01");
  const id = await issue(request, clientId, groupId, { sessions: 2 });
  expect(await stateOf(request, clientId, id)).toMatchObject({ endDate: "2047-04-30" });

  await setDate(request, "2047-04-22");
  expect(await stateOf(request, clientId, id)).toMatchObject({ endingSoon: [] });

  await setDate(request, "2047-04-23");
  expect(await stateOf(request, clientId, id)).toMatchObject({ endingSoon: ["BY_DATE"] });
  const session = await sessionOn(request, groupId, "2047-04-23");
  await attend(request, session, clientId);
  expect(await stateOf(request, clientId, id)).toMatchObject({
    endingSoon: ["BY_DATE", "BY_SESSIONS"],
  });

  const { clients } = await call(request, "clients/list", {});
  snap("список клиентов", clients.find((c) => c.id === clientId)?.memberships);
  snap("состав группы", await call(request, "groups/roster", { groupId }));

  await setDate(request, "2047-05-01");
  const expired = await stateOf(request, clientId, id);
  expect(expired).toMatchObject({ termPosition: "EXPIRED", endingSoon: [], closePending: true });
  snap("состав группы после срока", await call(request, "groups/roster", { groupId }));

  const stranger = await otherOrganization();
  expect((await call(stranger.api, "memberships/list", { clientId })).memberships).toEqual([]);
  snap(
    "заморозка абонемента другой организации",
    await callError(stranger.api, "memberships/freeze", {
      membershipId: id,
      startDate: "2047-05-02",
      endDate: "2047-05-05",
      reason: "Чужой",
    }),
  );
});

scenario("T06 истечение с остатком создаёт задачу через бизнес-процесс", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2048-05-01");
  const legacy = await request.post("/api/memberships/issue", {
    data: {
      id: uuidv7(),
      clientId,
      tariffPlanId: null,
      name: "Устаревший режим",
      sessions: 8,
      groupIds: [groupId],
      durationValue: 10,
      durationUnit: "DAYS",
      price: rub(3000),
      activationMode: "IMMEDIATE",
      closeMode: "ON_EXPIRY",
    },
  });
  expect(legacy.status()).toBe(400);
  expect(await legacy.json()).toMatchObject({ code: "INVALID_REQUEST" });
  expect((await call(request, "memberships/list", { clientId })).memberships).toEqual([]);

  const onLastSession = await issue(request, clientId, groupId, {
    name: "Закрывается последним списанием",
    durationValue: 10,
    durationUnit: "DAYS",
    closeMode: "ON_LAST_SESSION",
  });
  const manual = await issue(request, clientId, groupId, {
    name: "Закрывается вручную",
    durationValue: 10,
    durationUnit: "DAYS",
  });

  await setDate(request, "2048-05-10");
  await runJob(request, "memberships");
  expect((await call(request, "tasks/list", { clientId })).tasks).toEqual([]);
  expect((await call(request, "notifications", {})).notifications).toEqual([]);

  await setDate(request, "2048-05-11");
  await runJob(request, "memberships");
  await drain(request);
  for (const id of [onLastSession, manual]) {
    expect(await stateOf(request, clientId, id)).toMatchObject({
      type: "active",
      termPosition: "EXPIRED",
      closePending: true,
    });
  }
  expect((await call(request, "tasks/list", { clientId })).tasks).toHaveLength(2);

  await runJob(request, "memberships");
  await drain(request);
  expect((await call(request, "tasks/list", { clientId })).tasks).toHaveLength(2);
  expect((await call(request, "notifications", {})).notifications).toEqual([]);
});

scenario("T07 ручное закрытие и отзыв; T09 список и история", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2049-02-01");
  const active = await issue(request, clientId, groupId);
  const inactive = await issue(request, clientId, groupId, {
    activationMode: "ON_DATE",
    activateOn: "2049-03-01",
  });

  await call(request, "memberships/close", { membershipId: active });
  expect(await stateOf(request, clientId, active)).toMatchObject({
    type: "closed",
    closedOn: "2049-02-01",
    reason: "MANUAL",
  });
  snap(
    "повторное закрытие",
    await callError(request, "memberships/close", { membershipId: active }),
  );
  snap(
    "закрытие неактивированного",
    await callError(request, "memberships/close", { membershipId: inactive }),
  );

  await call(request, "memberships/revoke", { membershipId: inactive });
  expect((await stateOf(request, clientId, inactive)).type).toBe("revoked");
  snap(
    "повторный отзыв",
    await callError(request, "memberships/revoke", { membershipId: inactive }),
  );

  snap("список", await call(request, "memberships/list", { clientId }));
  snap("история закрытого", await call(request, "memberships/history", { membershipId: active }));
  const stranger = await otherOrganization();
  snap(
    "история абонемента другой организации",
    await callError(stranger.api, "memberships/history", { membershipId: active }),
  );
  snap(
    "закрытие абонемента другой организации",
    await callError(stranger.api, "memberships/close", { membershipId: active }),
  );
});

scenario("T08 долги за занятия до активации и задача «Проверить клиента»", async ({ request }) => {
  const { groupId, clientId } = await clientInGroup(request);
  await setDate(request, "2050-03-10");
  const first = await sessionOn(request, groupId, "2050-03-10");
  await attend(request, first, clientId);
  const id = await issue(request, clientId, groupId, {
    activationMode: "ON_DATE",
    activateOn: "2050-03-15",
  });

  await setDate(request, "2050-03-12");
  const second = await sessionOn(request, groupId, "2050-03-12");
  await attend(request, second, clientId);
  const debts = await call(request, "clients/unpaid-sessions", { clientId });
  expect(debts.sessions.map((s) => s.sessionId)).toEqual([first, second]);
  snap("долги до активации", debts);

  await setDate(request, "2050-03-15");
  await runJob(request, "memberships");
  expect(await stateOf(request, clientId, id)).toMatchObject({
    type: "active",
    startDate: "2050-03-15",
  });
  const { tasks } = await call(request, "tasks/list", { clientId });
  expect(tasks).toHaveLength(1);
  snap("задача проверить клиента", tasks);

  const third = await sessionOn(request, groupId, "2050-03-15");
  await attend(request, third, clientId);
  expect((await membership(request, clientId, id)).sessionsRemaining).toBe(7);
  expect(
    (await call(request, "clients/unpaid-sessions", { clientId })).sessions.map((s) => s.sessionId),
  ).toEqual([first, second]);

  await call(request, "memberships/repay-debt", { membershipId: id, sessionIds: [first, second] });
  expect((await call(request, "clients/unpaid-sessions", { clientId })).sessions).toEqual([]);
  expect((await membership(request, clientId, id)).sessionsRemaining).toBe(5);
  snap("после погашения", await withHistory(request, clientId, id));

  await runJob(request, "memberships");
  expect((await call(request, "tasks/list", { clientId })).tasks).toHaveLength(1);
  snap(
    "повторное погашение",
    await callError(request, "memberships/repay-debt", { membershipId: id, sessionIds: [first] }),
  );
  expect((await membership(request, clientId, id)).sessionsRemaining).toBe(5);
});
