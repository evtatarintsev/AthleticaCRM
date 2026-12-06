import type { APIRequestContext } from "@playwright/test";
import { otherOrganization } from "../../support/actors";
import { z } from "zod";
import { call } from "../../support/api";
import { createGroup, createSession } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

/** Тело отказа API: код ошибки. */
const ErrorCodeSchema = z.object({ code: z.string() });

/** Статус занятия [id]. */
async function statusOf(request: APIRequestContext, id: string): Promise<string> {
  return (await call(request, "sessions/detail", { id })).status;
}

/*
 * Ошибка ktor-эмиттера (исправлена в a3752bb0): path-параметр читался из `call.parameters`, где query
 * идёт первым, и `?id=` в строке запроса подменял занятие из пути. `call()` строит URL сам и query к
 * телу не добавляет, поэтому запросы с подменой — напрямую `request.post`.
 */
scenario("S12 идентификатор занятия берётся из пути, а не из query", async ({ request }) => {
  const groupId = await createGroup(request, "Взрослые");
  const target = await createSession(request, groupId, "2040-03-05");
  const decoy = await createSession(request, groupId, "2040-03-06");

  const cancelled = await request.post(`/api/sessions/${target}/cancel?id=${decoy}`);
  expect(cancelled.status()).toBe(200);
  expect(await statusOf(request, target)).toBe("CANCELLED");
  expect(await statusOf(request, decoy)).toBe("SCHEDULED");

  const { halls } = await call(request, "halls/list", undefined);
  const moved = await request.post(`/api/sessions/${decoy}/reschedule?id=${target}`, {
    data: {
      newDate: "2040-03-07",
      newStartTime: "10:00:00",
      newEndTime: "11:00:00",
      newHallId: halls[0]?.id ?? "",
    },
  });
  expect(moved.status()).toBe(200);
  const detail = await call(request, "sessions/detail", { id: decoy });
  snap("перенесено занятие из пути", detail);
  expect([detail.id, detail.date, detail.isRescheduled]).toEqual([decoy, "2040-03-07", true]);

  const stranger = await otherOrganization();
  const foreign = await createSession(
    stranger.api,
    await createGroup(stranger.api, "Чужая"),
    "2040-03-05",
  );
  const refused = await request.post(`/api/sessions/${foreign}/cancel?id=${decoy}`);
  snap("чужое занятие в пути, своё в query", {
    status: refused.status(),
    code: z.parse(ErrorCodeSchema, await refused.json()).code,
  });
  expect(refused.status()).toBe(400);
  expect(await statusOf(request, decoy)).toBe("SCHEDULED");
  expect(await statusOf(stranger.api, foreign)).toBe("SCHEDULED");
});
