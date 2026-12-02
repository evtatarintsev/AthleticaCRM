import { describe, expect, it } from "vitest";
import { InstantSchema } from "../api/generated/contracts";
import { ago } from "./ago";

const NOW = new Date("2026-11-20T12:00:00Z");

/** Момент на [seconds] секунд раньше [NOW]. */
function before(seconds: number) {
  return InstantSchema.parse(new Date(NOW.getTime() - seconds * 1000).toISOString());
}

describe("ago", () => {
  it("недавнее — относительным временем", () => {
    expect(ago(before(10), NOW, "ru")).toBe("сейчас");
    expect(ago(before(120), NOW, "ru")).toBe("2 минуты назад");
    expect(ago(before(6 * 3_600), NOW, "ru")).toBe("6 часов назад");
    expect(ago(before(86_400), NOW, "ru")).toBe("вчера");
  });

  it("старше недели — дата", () => {
    expect(ago(before(8 * 86_400), NOW, "ru")).toBe("12 нояб. 2026 г.");
  });
});
