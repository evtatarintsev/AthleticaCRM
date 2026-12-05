import { describe, expect, it } from "vitest";
import { LocalDateSchema } from "@/api/generated/contracts";
import {
  defaultReportSearch,
  reportFilter,
  reportPeriod,
  ReportSearchSchema,
} from "./reportSearch";

const today = LocalDateSchema.parse("2026-11-27");

/** Период по адресу [search] при сегодня 27 ноября 2026. */
function period(search: Record<string, string>) {
  return reportPeriod(ReportSearchSchema.parse(search), today);
}

describe("ReportSearchSchema", () => {
  it("неверные параметры отбрасываются", () => {
    expect(ReportSearchSchema.parse({ view: "chart", branch: "nope", from: "2026-13-01" })).toEqual(
      defaultReportSearch,
    );
    expect(defaultReportSearch).toEqual({ view: "cards" });
  });
});

describe("reportPeriod", () => {
  it("адрес без дат — с 1-го числа по сегодня", () => {
    expect(period({})).toEqual({ from: "2026-11-01", to: "2026-11-27" });
  });

  it("1-го числа период по умолчанию — один день", () => {
    expect(reportPeriod(defaultReportSearch, LocalDateSchema.parse("2026-12-01"))).toEqual({
      from: "2026-12-01",
      to: "2026-12-01",
    });
  });

  it("даты из адреса применяются", () => {
    expect(period({ from: "2026-10-11", to: "2026-10-20" })).toEqual({
      from: "2026-10-11",
      to: "2026-10-20",
    });
    expect(period({ from: "2025-11-27", to: "2026-11-27" })).toEqual({
      from: "2025-11-27",
      to: "2026-11-27",
    });
  });

  it("неверный период в адресе заменяется периодом по умолчанию", () => {
    const fallback = { from: "2026-11-01", to: "2026-11-27" };
    expect(period({ from: "2026-10-01" })).toEqual(fallback);
    expect(period({ from: "2026-11-20", to: "2026-11-10" })).toEqual(fallback);
    expect(period({ from: "2026-11-01", to: "2026-11-30" })).toEqual(fallback);
    expect(period({ from: "2025-11-26", to: "2026-11-27" })).toEqual(fallback);
  });

  it("запрос — даты периода и филиал", () => {
    const search = ReportSearchSchema.parse({
      from: "2026-10-01",
      to: "2026-10-10",
      view: "table",
    });
    expect(reportFilter(search, today)).toEqual({
      from: "2026-10-01",
      to: "2026-10-10",
      branchId: null,
    });
    expect(search.view).toBe("table");
  });
});
