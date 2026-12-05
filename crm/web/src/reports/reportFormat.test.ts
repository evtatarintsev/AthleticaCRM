import { describe, expect, it } from "vitest";
import { DateRangeSchema, type ReportValue } from "@/api/generated/contracts";
import { createFormatters } from "@/i18n/format";
import { createTranslator } from "@/i18n/messages";
import { ru } from "@/i18n/ru";
import { baseNote, changeNote, reportChange } from "./reportFormat";

const i18n = { t: createTranslator<typeof ru>("ru", ru), format: createFormatters("ru") };

describe("подписи прошлого периода", () => {
  it("значение за прошлый период — с его датами", () => {
    const september = DateRangeSchema.parse({ from: "2026-09-01", to: "2026-09-27" });
    expect(baseNote(i18n, september, "161 шт.").replace(/\s/g, " ")).toBe(
      "за 1–27 сентября 2026 г. было 161 шт.",
    );
  });

  it("плитка — «к прошлому периоду», без названия месяца", () => {
    expect(changeNote(i18n, { text: "▲ 9,2%", tone: "good" })).toBe("▲ 9,2% к прошлому периоду");
  });
});

/** Сумма в рублях из минорных единиц [minorUnits]. */
function rub(minorUnits: number): ReportValue {
  return { type: "amount", amount: { minorUnits, currency: "RUB" } };
}

describe("reportChange", () => {
  it("рост суммы — относительное изменение", () => {
    expect(reportChange(rub(150), rub(100))).toBe(0.5);
  });

  it("рост от отрицательной суммы остаётся ростом", () => {
    expect(reportChange(rub(50), rub(-100))).toBe(1.5);
    expect(reportChange(rub(-200), rub(-100))).toBe(-1);
  });

  it("сравнивать не с чем", () => {
    expect(reportChange(rub(100), null)).toBeNull();
    expect(reportChange(rub(100), rub(0))).toBeNull();
  });
});
