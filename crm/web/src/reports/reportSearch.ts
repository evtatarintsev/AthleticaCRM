import { z } from "zod";
import type { ApiClient } from "@/api/client";
import {
  BranchIdSchema,
  DateRangeSchema,
  LocalDateSchema,
  type DateRange,
  type LocalDate,
  type ReportFilter,
} from "@/api/generated/contracts";
import { addDays, todayLocalDate } from "@/lib/localDate";
import { useSession } from "@/query/session";

/** Наибольшая длина периода в днях — как `ReportPeriod.MAX_DAYS` на сервере. */
export const MAX_PERIOD_DAYS = 366;

/** Период [from] … [to] не длиннее [MAX_PERIOD_DAYS] дней. */
export function isPeriodShortEnough(from: LocalDate, to: LocalDate): boolean {
  return to <= addDays(from, MAX_PERIOD_DAYS - 1);
}

/**
 * Период [from] … [to] допустим при сегодняшней дате [today]: начало не позже конца, конец не
 * позже сегодня и не длиннее [MAX_PERIOD_DAYS] дней. Источник истины — проверка на сервере.
 */
export function isPeriodValid(from: LocalDate, to: LocalDate, today: LocalDate): boolean {
  return from <= to && to <= today && isPeriodShortEnough(from, to);
}

/** Период по умолчанию: с 1-го числа месяца [today] по [today]. */
export function defaultPeriod(today: LocalDate): DateRange {
  return DateRangeSchema.parse({ from: `${today.slice(0, 7)}-01`, to: today });
}

/**
 * Фильтры раздела «Отчёты» в search-параметрах `/reports` и `/reports/$reportId`. Схема проверяет
 * только формат: неверное значение отбрасывается. Даты без проверки периода — её делает
 * [reportPeriod], которому нужна сегодняшняя дата организации.
 */
export const ReportSearchSchema = z.object({
  from: LocalDateSchema.optional().catch(undefined),
  to: LocalDateSchema.optional().catch(undefined),
  branch: BranchIdSchema.optional().catch(undefined),
  view: z.enum(["cards", "table"]).catch("cards").default("cards"),
});

/** Разобранные фильтры раздела «Отчёты». */
export type ReportSearch = z.output<typeof ReportSearchSchema>;

/** Фильтры по умолчанию: период по умолчанию, все филиалы, карточки. */
export const defaultReportSearch: ReportSearch = ReportSearchSchema.parse({});

/**
 * Период отчётов по адресу [search] при сегодняшней дате [today]: даты из адреса, если период
 * допустим, иначе период по умолчанию.
 */
export function reportPeriod(search: ReportSearch, today: LocalDate): DateRange {
  const { from, to } = search;
  return from !== undefined && to !== undefined && isPeriodValid(from, to, today)
    ? { from, to }
    : defaultPeriod(today);
}

/** Запрос отчётов по фильтрам адреса [search] при сегодняшней дате [today]. */
export function reportFilter(search: ReportSearch, today: LocalDate): ReportFilter {
  const { from, to } = reportPeriod(search, today);
  return { from, to, branchId: search.branch ?? null };
}

/** Сегодняшняя дата в часовом поясе организации текущей сессии. */
export function useOrgToday(api: ApiClient): LocalDate {
  return todayLocalDate(useSession(api).orgInfo.timezone);
}
