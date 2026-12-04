import type { APIRequestContext } from "@playwright/test";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { addToGroup, createClient } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import { snap } from "../../support/snap";
import { clientInGroup, issue, membership, sessionOn, setDate } from "../time/helpers";

/*
 * Год сценариев посещаемости — 2030: файл идёт в проекте `time` первым по алфавиту
 * (распределение годов — в `scenarios/time/helpers.ts`).
 */

/** Метка посещения [name] из справочника организации по умолчанию. */
async function labelId(request: APIRequestContext, name: string): Promise<string> {
  const { labels } = await call(request, "attendance-labels/list", {});
  const label = labels.find((l) => l.name === name);
  if (label === undefined) {
    throw new Error(`Нет метки ${name}`);
  }
  return label.id;
}

/** Присутствие участника [clientId] в журнале занятия [sessionId]. */
async function presenceOf(request: APIRequestContext, sessionId: string, clientId: string) {
  const { participants } = await call(request, "sessions/journal", { sessionId });
  return participants.find((p) => p.clientId === clientId)?.presence;
}

scenario("A01 A03 отметка в журнале и разовый участник", async ({ request }) => {
  await setDate(request, "2030-03-04");
  const { groupId, clientId } = await clientInGroup(request);
  const guest = await createClient(request, "Лев");
  const sessionId = await sessionOn(request, groupId, "2030-03-04");
  const late = await labelId(request, "Опоздал");
  const ill = await labelId(request, "Болеет");
  snap("журнал до отметок", await call(request, "sessions/journal", { sessionId }));

  snap(
    "отметка с меткой",
    await call(request, "sessions/journal/mark", {
      sessionId,
      clientId,
      presence: "PRESENT",
      labelIds: [late],
    }),
  );
  expect(await presenceOf(request, sessionId, clientId)).toBe("PRESENT");
  snap(
    "клиент не в журнале",
    await callError(request, "sessions/journal/mark", {
      sessionId,
      clientId: guest,
      presence: "PRESENT",
    }),
  );
  snap(
    "отсутствие без метки",
    await callError(request, "sessions/journal/mark", { sessionId, clientId, presence: "ABSENT" }),
  );
  snap(
    "метка присутствия на отсутствии",
    await callError(request, "sessions/journal/mark", {
      sessionId,
      clientId,
      presence: "ABSENT",
      labelIds: [late],
    }),
  );
  snap(
    "метки без отметки",
    await callError(request, "sessions/journal/mark", {
      sessionId,
      clientId,
      presence: null,
      labelIds: [ill],
    }),
  );
  expect(await presenceOf(request, sessionId, clientId)).toBe("PRESENT");

  snap(
    "разовый участник",
    await call(request, "sessions/journal/add-participant", { sessionId, clientId: guest }),
  );
  snap(
    "разовый участник повторно",
    await callError(request, "sessions/journal/add-participant", { sessionId, clientId: guest }),
  );
  snap(
    "удаление постоянного участника",
    await callError(request, "sessions/journal/remove-participant", { sessionId, clientId }),
  );
  const removed = await call(request, "sessions/journal/remove-participant", {
    sessionId,
    clientId: guest,
  });
  expect(removed.participants.map((p) => p.clientId)).toEqual([clientId]);

  const stranger = await otherOrganization();
  const strangerClient = await createClient(stranger.api, "Чужой");
  snap(
    "клиент другой организации",
    await callError(request, "sessions/journal/add-participant", {
      sessionId,
      clientId: strangerClient,
    }),
  );
  snap(
    "отметка в занятии другой организации",
    await callError(stranger.api, "sessions/journal/mark", {
      sessionId,
      clientId,
      presence: "ABSENT",
      labelIds: [ill],
    }),
  );
  expect(await presenceOf(request, sessionId, clientId)).toBe("PRESENT");
});

scenario("A02 оставшиеся отсутствуют, отменённое занятие", async ({ request }) => {
  await setDate(request, "2030-03-05");
  const { groupId, clientId } = await clientInGroup(request);
  const second = await createClient(request, "Лев");
  await addToGroup(request, second, groupId);
  const sessionId = await sessionOn(request, groupId, "2030-03-05");
  await call(request, "sessions/journal/mark", { sessionId, clientId, presence: "PRESENT" });

  snap(
    "метка присутствия для отсутствующих",
    await callError(request, "sessions/journal/mark-remaining-absent", {
      sessionId,
      labelId: await labelId(request, "Опоздал"),
    }),
  );
  const journal = await call(request, "sessions/journal/mark-remaining-absent", {
    sessionId,
    labelId: await labelId(request, "Болеет"),
  });
  snap("оставшиеся отсутствуют", journal);
  expect(journal.participants.map((p) => [p.clientId, p.presence])).toEqual([
    [clientId, "PRESENT"],
    [second, "ABSENT"],
  ]);

  const cancelled = await sessionOn(request, groupId, "2030-03-05", "00:02:00");
  await call(request, "sessions/{id}/cancel", undefined, { id: cancelled });
  snap(
    "отметка в отменённом",
    await callError(request, "sessions/journal/mark", {
      sessionId: cancelled,
      clientId,
      presence: "PRESENT",
    }),
  );
  snap(
    "оставшиеся в отменённом",
    await callError(request, "sessions/journal/mark-remaining-absent", {
      sessionId: cancelled,
      labelId: await labelId(request, "Болеет"),
    }),
  );
});

scenario("A04 проведение занятия списывает с абонемента", async ({ request }) => {
  await setDate(request, "2030-03-06");
  const { groupId, clientId } = await clientInGroup(request);
  const membershipId = await issue(request, clientId, groupId);
  const sessionId = await sessionOn(request, groupId, "2030-03-06");

  snap("журнал не заполнен", await callError(request, "sessions/complete", { sessionId }));
  const later = await sessionOn(request, groupId, "2030-03-06", "23:00:00");
  await call(request, "sessions/journal/mark", {
    sessionId: later,
    clientId,
    presence: "PRESENT",
  });
  snap("занятие не началось", await callError(request, "sessions/complete", { sessionId: later }));

  await call(request, "sessions/journal/mark", { sessionId, clientId, presence: "PRESENT" });
  snap("предпросмотр списания", await call(request, "sessions/debit-preview", { sessionId }));
  snap("проведено", await call(request, "sessions/complete", { sessionId }));
  await drain(request);
  expect((await membership(request, clientId, membershipId)).sessionsRemaining).toBe(7);

  snap("повторное проведение", await callError(request, "sessions/complete", { sessionId }));
  snap(
    "снятие отметки в проведённом",
    await callError(request, "sessions/journal/mark", { sessionId, clientId, presence: null }),
  );
  const guest = await createClient(request, "Лев");
  snap(
    "участник в проведённом",
    await callError(request, "sessions/journal/add-participant", { sessionId, clientId: guest }),
  );
  expect((await membership(request, clientId, membershipId)).sessionsRemaining).toBe(7);
});

scenario("A06 A07 посещаемость группы и история клиента", async ({ request }) => {
  await setDate(request, "2030-03-18");
  const { groupId, clientId } = await clientInGroup(request);
  const second = await createClient(request, "Лев");
  await addToGroup(request, second, groupId);
  const sessions = [
    await sessionOn(request, groupId, "2030-03-18"),
    await sessionOn(request, groupId, "2030-03-19"),
    await sessionOn(request, groupId, "2030-03-20"),
  ];
  await setDate(request, "2030-03-21");
  const ill = await labelId(request, "Болеет");
  const late = await labelId(request, "Опоздал");
  const mark = (
    sessionId: string,
    client: string,
    presence: "PRESENT" | "ABSENT",
    labelIds: string[] = [],
  ) => call(request, "sessions/journal/mark", { sessionId, clientId: client, presence, labelIds });
  const [first = "", middle = "", last = ""] = sessions;
  await mark(first, clientId, "PRESENT");
  await mark(first, second, "ABSENT", [ill]);
  await mark(middle, clientId, "PRESENT", [late]);
  await mark(middle, second, "PRESENT");
  await mark(last, clientId, "ABSENT", [ill]);
  await mark(last, second, "PRESENT");
  for (const sessionId of sessions) {
    await call(request, "sessions/complete", { sessionId });
  }

  const group = await call(request, "attendance/group", {
    groupId,
    from: "2030-03-01",
    to: "2030-03-31",
  });
  snap("посещаемость группы", group);
  expect(group.participants.map((p) => [p.name, p.presentCount, p.absentCount])).toEqual([
    ["Вера", 2, 1],
    ["Лев", 2, 1],
  ]);
  const partial = await call(request, "attendance/group", {
    groupId,
    from: "2030-03-19",
    to: "2030-03-19",
  });
  expect(partial.sessions.map((s) => s.date)).toEqual(["2030-03-19"]);

  const history = await call(request, "attendance/client", {
    clientId,
    from: "2030-03-01",
    to: "2030-03-31",
  });
  snap("история клиента", history);
  expect(history.items.map((i) => i.presence)).toEqual(["PRESENT", "PRESENT", "ABSENT"]);

  snap(
    "конец раньше начала",
    await callError(request, "attendance/group", { groupId, from: "2030-03-31", to: "2030-03-01" }),
  );
  snap(
    "период длиннее года",
    await callError(request, "attendance/client", {
      clientId,
      from: "2030-01-01",
      to: "2031-01-02",
    }),
  );
  const stranger = await otherOrganization();
  const foreign = await call(stranger.api, "attendance/client", {
    clientId,
    from: "2030-03-01",
    to: "2030-03-31",
  });
  snap("история клиента другой организации", foreign);
  expect(foreign.items).toEqual([]);
});
