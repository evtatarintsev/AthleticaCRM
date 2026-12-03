import { describe, expect, it } from "vitest";
import { ClientAppVisitsResponseSchema } from "../api/generated/contracts";
import { monthCells } from "./calendar";

/** Ноябрь 2026 (начинается в воскресенье): был 3-го, не был 13-го, сегодня 20-е, впереди 20-е и 24-е. */
const NOVEMBER = ClientAppVisitsResponseSchema.parse({
  monthStart: "2026-11-01",
  visits: [
    {
      sessionId: "0190a000-0000-7000-8000-000000000010",
      date: "2026-11-03",
      startTime: "18:00:00",
      groupName: "Футбол",
      presence: "PRESENT",
    },
    {
      sessionId: "0190a000-0000-7000-8000-000000000011",
      date: "2026-11-13",
      startTime: "18:00:00",
      groupName: "Футбол",
      presence: "ABSENT",
    },
  ],
  presentCount: 1,
  planned: ["2026-11-20", "2026-11-24"],
  today: "2026-11-20",
});

describe("monthCells", () => {
  it("месяц с понедельника: пустые клетки до первого числа и все дни месяца", () => {
    const cells = monthCells(NOVEMBER);

    expect(cells.slice(0, 6)).toEqual([null, null, null, null, null, null]);
    expect(cells[6]).toEqual({ day: 1, state: "none" });
    expect(cells).toHaveLength(6 + 30);
  });

  it("был, не был, сегодня важнее «впереди», впереди", () => {
    const states = Object.fromEntries(
      monthCells(NOVEMBER).flatMap((it) => (it === null ? [] : [[it.day, it.state]])),
    );

    expect([states[3], states[13], states[20], states[24], states[25]]).toEqual([
      "was",
      "miss",
      "today",
      "plan",
      "none",
    ]);
  });
});
