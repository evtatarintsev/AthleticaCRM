import { useState } from "react";
import { CalendarIcon, ChevronLeftIcon, ChevronRightIcon } from "lucide-react";
import { LocalDateSchema, type DateRange, type LocalDate } from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { NativeSelect } from "@/components/ui/native-select";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useI18n } from "@/i18n/context";
import { addDays, dayOfWeekOf, WEEK_DAYS } from "@/lib/localDate";
import { cn } from "@/lib/utils";
import { isPeriodShortEnough } from "./reportSearch";

/** Показываемый месяц календаря: год и месяц с нуля. */
interface ShownMonth {
  readonly year: number;
  readonly month: number;
}

/** Черновик выбора: начало и конец; `null` — конец ещё не выбран. */
interface Draft {
  readonly start: LocalDate;
  readonly end: LocalDate | null;
}

/** Месяц, которому принадлежит дата [date]. */
function monthOf(date: LocalDate): ShownMonth {
  return { year: Number(date.slice(0, 4)), month: Number(date.slice(5, 7)) - 1 };
}

/** Месяц [shown], сдвинутый на [delta] месяцев. */
function shiftMonth(shown: ShownMonth, delta: number): ShownMonth {
  const index = shown.year * 12 + shown.month + delta;
  return { year: Math.floor(index / 12), month: index % 12 };
}

/** Первое число месяца [shown]. */
function firstDay(shown: ShownMonth): LocalDate {
  return LocalDateSchema.parse(
    `${String(shown.year).padStart(4, "0")}-${String(shown.month + 1).padStart(2, "0")}-01`,
  );
}

/** Все дни месяца [shown] по порядку. */
function monthDays(shown: ShownMonth): readonly LocalDate[] {
  const first = firstDay(shown);
  const prefix = first.slice(0, 7);
  return Array.from({ length: 31 }, (_, i) => addDays(first, i)).filter((d) =>
    d.startsWith(prefix),
  );
}

/** Сравнение месяцев: отрицательное — [a] раньше [b]. */
function compareMonths(a: ShownMonth, b: ShownMonth): number {
  return a.year * 12 + a.month - (b.year * 12 + b.month);
}

/** Черновик после нажатия на день [day]: начало, конец или новое начало. */
function picked(draft: Draft, day: LocalDate): Draft {
  if (draft.end !== null) {
    return { start: day, end: null };
  }
  return day < draft.start ? { start: day, end: draft.start } : { start: draft.start, end: day };
}

/**
 * Выбор периода отчётов: кнопка с датами [value] открывает календарь. Первое нажатие на день —
 * начало, второе — конец (раньше начала — даты меняются местами). Дни после [today] недоступны,
 * период длиннее 366 дней не применяется. [onApply] вызывается только по «Показать»; Esc и
 * нажатие мимо закрывают календарь без изменений.
 */
export function PeriodCalendar({
  value,
  today,
  onApply,
}: {
  readonly value: DateRange;
  readonly today: LocalDate;
  readonly onApply: (period: DateRange) => void;
}) {
  const { t, format, locale } = useI18n();
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<Draft>({ start: value.from, end: value.to });
  const [shown, setShown] = useState<ShownMonth>(monthOf(value.to));
  const todayMonth = monthOf(today);
  const end = draft.end;
  const tooLong = end !== null && !isPeriodShortEnough(draft.start, end);
  const weekdays = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" });
  const months = new Intl.DateTimeFormat(locale, { month: "long", timeZone: "UTC" });
  const days = monthDays(shown);
  const firstWeekday = WEEK_DAYS.indexOf(dayOfWeekOf(firstDay(shown)));
  const years = Array.from(
    { length: todayMonth.year - Math.min(shown.year, todayMonth.year - 5) + 1 },
    (_, i) => todayMonth.year - i,
  );
  const showMonth = (next: ShownMonth) => {
    setShown(compareMonths(next, todayMonth) > 0 ? todayMonth : next);
  };
  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        if (next) {
          setDraft({ start: value.from, end: value.to });
          setShown(monthOf(value.to));
        }
        setOpen(next);
      }}
    >
      <PopoverTrigger asChild>
        <Button variant="outline" aria-label={t("reports.period.label")} className="font-semibold">
          <CalendarIcon aria-hidden />
          {format.dateRange(value.from, value.to)}
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        collisionPadding={16}
        aria-label={t("reports.period.choose")}
        className="w-[min(20rem,calc(100vw-2rem))] space-y-3"
      >
        <div className="flex items-center gap-1.5">
          <Button
            variant="outline"
            size="icon"
            aria-label={t("reports.period.prevMonth")}
            onClick={() => {
              showMonth(shiftMonth(shown, -1));
            }}
          >
            <ChevronLeftIcon aria-hidden />
          </Button>
          <div className="min-w-0 flex-1">
            <NativeSelect
              aria-label={t("reports.period.month")}
              value={shown.month}
              onChange={(e) => {
                showMonth({ year: shown.year, month: Number(e.target.value) });
              }}
            >
              {Array.from({ length: 12 }, (_, month) => (
                <option
                  key={month}
                  value={month}
                  disabled={compareMonths({ year: shown.year, month }, todayMonth) > 0}
                >
                  {months.format(Date.UTC(2000, month, 1))}
                </option>
              ))}
            </NativeSelect>
          </div>
          <div className="w-24 flex-none">
            <NativeSelect
              aria-label={t("reports.period.year")}
              value={shown.year}
              onChange={(e) => {
                showMonth({ year: Number(e.target.value), month: shown.month });
              }}
            >
              {years.map((year) => (
                <option key={year} value={year}>
                  {year}
                </option>
              ))}
            </NativeSelect>
          </div>
          <Button
            variant="outline"
            size="icon"
            aria-label={t("reports.period.nextMonth")}
            disabled={compareMonths(shown, todayMonth) >= 0}
            onClick={() => {
              showMonth(shiftMonth(shown, 1));
            }}
          >
            <ChevronRightIcon aria-hidden />
          </Button>
        </div>
        <div className="grid grid-cols-7 gap-y-0.5 text-center text-sm">
          {WEEK_DAYS.map((day, i) => (
            <div key={day} className="text-muted-foreground py-1 text-xs">
              {weekdays.format(Date.UTC(2024, 0, 1 + i))}
            </div>
          ))}
          {Array.from({ length: firstWeekday }, (_, i) => (
            <div key={`gap-${String(i)}`} />
          ))}
          {days.map((day) => {
            const last = end ?? draft.start;
            const isEnd = day === draft.start || day === last;
            const inside = day > draft.start && day < last;
            return (
              <button
                key={day}
                type="button"
                aria-label={format.date(day)}
                aria-pressed={isEnd || inside}
                disabled={day > today}
                className={cn(
                  "h-9 rounded-md disabled:cursor-default disabled:opacity-30",
                  isEnd
                    ? "bg-primary text-primary-foreground font-bold"
                    : inside
                      ? "bg-primary/10 rounded-none"
                      : "hover:bg-muted",
                )}
                onClick={() => {
                  setDraft(picked(draft, day));
                }}
              >
                {Number(day.slice(8))}
              </button>
            );
          })}
        </div>
        <div className="space-y-2 border-t pt-3 text-sm">
          {end === null ? (
            <p>
              <b>{t("reports.period.since", { date: format.dayMonth(draft.start) })}</b>
              <br />
              <span className="text-muted-foreground">{t("reports.period.pickEnd")}</span>
            </p>
          ) : (
            <p className="font-bold">{format.dateRange(draft.start, end)}</p>
          )}
          {tooLong && <p className="text-destructive">{t("reports.period.tooLong")}</p>}
          <Button
            className="w-full"
            disabled={end === null || tooLong}
            onClick={() => {
              if (end !== null) {
                onApply({ from: draft.start, to: end });
                setOpen(false);
              }
            }}
          >
            {t("reports.period.apply")}
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  );
}
