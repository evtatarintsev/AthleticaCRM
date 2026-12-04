import { anonymous } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createGroup } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";
import { attend, clientInGroup, sessionOn, setDate } from "./helpers";

scenario("T11 расписание «на сегодня» по установленной дате", async ({ request }) => {
  const groupId = await createGroup(request, "Взрослые");
  await setDate(request, "2040-01-02");
  const monday = await sessionOn(request, groupId, "2040-01-02", "18:00:00");
  const tuesday = await sessionOn(request, groupId, "2040-01-03", "18:00:00");

  const onMonday = await call(request, "home/today-sessions", undefined);
  expect(onMonday.date).toBe("2040-01-02");
  expect(onMonday.sessions.map((s) => s.sessionId)).toEqual([monday]);
  snap("понедельник", onMonday);

  await setDate(request, "2040-01-03");
  const onTuesday = await call(request, "home/today-sessions", undefined);
  expect(onTuesday.date).toBe("2040-01-03");
  expect(onTuesday.sessions.map((s) => s.sessionId)).toEqual([tuesday]);
  snap("вторник", onTuesday);

  const guest = await anonymous();
  snap("без сессии", await callError(guest, "home/today-sessions", undefined));
  await guest.dispose();
});

scenario(
  "T12 незакрытые занятия: начавшиеся без закрытого журнала, новые первыми",
  async ({ request }) => {
    const { groupId, clientId } = await clientInGroup(request);
    await setDate(request, "2040-02-10");
    const closed = await sessionOn(request, groupId, "2040-02-10", "00:00:00");
    const open = await sessionOn(request, groupId, "2040-02-10", "00:05:00");
    const later = await sessionOn(request, groupId, "2040-02-10", "20:00:00");
    await attend(request, closed, clientId);

    const unclosed = await call(request, "home/unclosed-sessions", {});
    expect(unclosed.sessions.map((s) => s.sessionId)).toEqual([open]);
    expect(unclosed.total).toBe(1);
    snap("незакрытые в день занятий", unclosed);

    await setDate(request, "2040-02-11");
    const nextDay = await call(request, "home/unclosed-sessions", {});
    expect(nextDay.sessions.map((s) => s.sessionId)).toEqual([later, open]);
    snap("незакрытые на следующий день", nextDay);

    const guest = await anonymous();
    snap("без сессии", await callError(guest, "home/unclosed-sessions", {}));
    await guest.dispose();
  },
);
