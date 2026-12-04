import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import {
  addToGroup,
  createClient,
  createGroup,
  createSession,
  rub,
  todayInOrg,
} from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import { snap } from "../../support/snap";

/**
 * Отмечает клиента [clientId] пришедшим на занятие [sessionId], проводит занятие и дожимает сверку
 * списаний: иначе она может дойти до занятия уже после выдачи абонемента и списать его сама.
 */
async function attend(request: APIRequestContext, sessionId: string, clientId: string) {
  await call(request, "sessions/journal/mark", { sessionId, clientId, presence: "PRESENT" });
  await call(request, "sessions/complete", { sessionId });
  await drain(request);
}

/** Неоплаченные занятия клиента [clientId] без даты: дата занятия — сегодняшняя, она проверяется отдельно. */
async function unpaidOf(request: APIRequestContext, clientId: string) {
  const { sessions } = await call(request, "clients/unpaid-sessions", { clientId });
  expect(sessions.every((session) => session.date === todayInOrg())).toBe(true);
  return sessions.map(({ sessionId, startTime, groupId, groupName }) => ({
    sessionId,
    startTime,
    groupId,
    groupName,
  }));
}

scenario("M16 неоплаченные занятия и погашение долга абонементом", async ({ request }) => {
  const groupId = await createGroup(request, "Взрослые");
  const clientId = await createClient(request, "Вера");
  await addToGroup(request, clientId, groupId);
  const first = await createSession(request, groupId, todayInOrg());
  const { halls } = await call(request, "halls/list", undefined);
  const second = uuidv7();
  await call(request, "sessions/create", {
    id: second,
    groupId,
    date: todayInOrg(),
    startTime: "00:02:00",
    endTime: "00:03:00",
    hallId: halls[0]?.id ?? "",
    employeeIds: [],
  });
  await attend(request, first, clientId);
  await attend(request, second, clientId);

  const unpaid = await unpaidOf(request, clientId);
  expect(unpaid.map((session) => session.sessionId)).toEqual([first, second]);
  snap("неоплаченные клиента", unpaid);

  const membershipId = uuidv7();
  await call(request, "memberships/issue", {
    id: membershipId,
    clientId,
    tariffPlanId: null,
    name: "Одно занятие",
    sessions: 1,
    groupIds: [groupId],
    durationValue: 1,
    durationUnit: "MONTHS",
    price: rub(500),
    activationMode: "IMMEDIATE",
    closeMode: "MANUAL",
  });
  const byMembership = await call(request, "memberships/unpaid-sessions", { membershipId });
  expect(byMembership.sessions.map((session) => session.sessionId)).toEqual([first, second]);

  snap(
    "погашение больше остатка",
    await callError(request, "memberships/repay-debt", {
      membershipId,
      sessionIds: [first, second],
    }),
  );
  snap(
    "погашение без занятий",
    await callError(request, "memberships/repay-debt", { membershipId, sessionIds: [] }),
  );
  await call(request, "memberships/repay-debt", { membershipId, sessionIds: [first] });

  const after = await unpaidOf(request, clientId);
  expect(after.map((session) => session.sessionId)).toEqual([second]);
  const { memberships } = await call(request, "memberships/list", { clientId });
  expect(memberships.find((m) => m.id === membershipId)?.sessionsRemaining).toBe(0);
  snap(
    "погашение уже погашенного",
    await callError(request, "memberships/repay-debt", { membershipId, sessionIds: [first] }),
  );
  const stranger = await otherOrganization();
  snap(
    "клиент другой организации",
    await callError(stranger.api, "clients/unpaid-sessions", { clientId }),
  );
});
