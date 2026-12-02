import type { ClientAppVisitsResponse } from "../api/generated/contracts";

/** День календаря посещений: был, не был, сегодня, занятие впереди или обычный день. */
export type DayState = "was" | "miss" | "today" | "plan" | "none";

/** Число месяца [day] с состоянием [state]. */
export interface CalendarDay {
  readonly day: number;
  readonly state: DayState;
}

/**
 * Клетки календаря месяца [month] с понедельника: `null` — пустые клетки перед первым числом,
 * дальше дни с состоянием. «Был» важнее «не был», отметка — важнее «сегодня», «сегодня» — важнее «впереди».
 */
export function monthCells(month: ClientAppVisitsResponse): readonly (CalendarDay | null)[] {
  const year = Number(month.monthStart.slice(0, 4));
  const monthNumber = Number(month.monthStart.slice(5, 7));
  const offset = (new Date(Date.UTC(year, monthNumber - 1, 1)).getUTCDay() + 6) % 7;
  const length = new Date(Date.UTC(year, monthNumber, 0)).getUTCDate();
  const prefix = month.monthStart.slice(0, 8);
  const marked = (date: string, presence: "PRESENT" | "ABSENT") =>
    month.visits.some((it) => it.date === date && it.presence === presence);

  const state = (date: string): DayState => {
    if (marked(date, "PRESENT")) {
      return "was";
    }
    if (marked(date, "ABSENT")) {
      return "miss";
    }
    if (date === month.today) {
      return "today";
    }
    return month.planned.some((it) => it === date) ? "plan" : "none";
  };

  return [
    ...Array.from({ length: offset }, () => null),
    ...Array.from({ length }, (_, index) => {
      const day = index + 1;
      return { day, state: state(`${prefix}${String(day).padStart(2, "0")}`) };
    }),
  ];
}
