import { useCallback, useState } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import {
  LocalDateSchema,
  type ClientAppProfileSchema,
  type ClientAppVisitsResponse,
  type LocalDate,
} from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { Failure } from "../ui/Failure";
import { ChevronLeftIcon, ChevronRightIcon } from "../ui/icons";
import { ScreenHead } from "../ui/ScreenHead";
import { useLoaded } from "../ui/useLoaded";
import { monthCells, type DayState } from "./calendar";

/** Первое число месяца, сдвинутого от [date] на [months]; считается в UTC, чтобы пояс браузера не сдвигал день. */
function shiftMonth(date: LocalDate, months: number): LocalDate {
  const shifted = new Date(`${date.slice(0, 7)}-01T00:00:00Z`);
  shifted.setUTCMonth(shifted.getUTCMonth() + months);
  return LocalDateSchema.parse(shifted.toISOString().slice(0, 10));
}

/** Сводка «N из M» месяца [month]: N — отметки «был», M — все отметки месяца. */
function Summary({ month }: { month: ClientAppVisitsResponse }) {
  const { t } = useI18n();
  return t("visits.summary", { present: month.presentCount, total: month.visits.length });
}

/**
 * Карточка посещений текущего месяца профиля [profile] на главной, загруженных через [api]:
 * «N из M» и ссылка на календарь. [onOpen] — открыть календарь посещений.
 */
export function VisitsBlock({
  api,
  profile,
  onOpen,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  onOpen: () => void;
}) {
  const { t } = useI18n();
  const { orgId, clientId } = profile;
  const { state, reload } = useLoaded<ClientAppVisitsResponse>(
    useCallback(() => api.call("client-app/visits", { orgId, clientId }), [api, orgId, clientId]),
  );
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      return (
        <button type="button" className="card" onClick={onOpen}>
          <span className="muted">{t("visits.monthTitle")}</span>
          <span className="stat">
            <Summary month={state.value} />
          </span>
          <span className="more-link">{t("visits.open")}</span>
        </button>
      );
  }
}

/** Подпись состояния дня [state] для экранного диктора; у обычного дня её нет. */
function useDayLabel() {
  const { t } = useI18n();
  return (state: DayState) => {
    switch (state) {
      case "was":
        return t("visits.present");
      case "miss":
        return t("visits.absent");
      case "today":
        return t("visits.today");
      case "plan":
        return t("visits.planned");
      case "none":
        return null;
    }
  };
}

/**
 * Календарь посещений профиля [profile] через [api]: месяц со стрелками, сводка «N из M» и дни —
 * был, не был, сегодня, занятие впереди. [onBack] — вернуться туда, откуда открыт.
 */
export function Visits({
  api,
  profile,
  onBack,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  onBack: () => void;
}) {
  const { t, locale } = useI18n();
  const dayLabel = useDayLabel();
  const { orgId, clientId } = profile;
  const [monthOf, setMonthOf] = useState<LocalDate | null>(null);
  const { state, reload } = useLoaded<ClientAppVisitsResponse>(
    useCallback(
      () => api.call("client-app/visits", { orgId, clientId, monthOf }),
      [api, orgId, clientId, monthOf],
    ),
  );
  const head = <ScreenHead title={t("visits.title")} onBack={onBack} />;
  switch (state.kind) {
    case "loading":
      return (
        <>
          {head}
          <p className="muted">{t("app.loading")}</p>
        </>
      );
    case "failed":
      return (
        <>
          {head}
          <Failure message={state.message} onRetry={reload} />
        </>
      );
    case "ready":
      break;
  }
  const month = state.value;
  const title = new Intl.DateTimeFormat(locale, {
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  const weekdays = new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" });
  return (
    <>
      {head}
      <section className="card">
        <div className="week">
          <button
            type="button"
            className="round"
            aria-label={t("visits.previous")}
            onClick={() => {
              setMonthOf((it) => shiftMonth(it ?? month.monthStart, -1));
            }}
          >
            <ChevronLeftIcon />
          </button>
          <span>{title.format(new Date(month.monthStart))}</span>
          <button
            type="button"
            className="round"
            aria-label={t("visits.following")}
            onClick={() => {
              setMonthOf((it) => shiftMonth(it ?? month.monthStart, 1));
            }}
          >
            <ChevronRightIcon />
          </button>
        </div>
        {month.visits.length === 0 ? (
          <p className="muted">{t("visits.empty")}</p>
        ) : (
          <p className="stat">
            <Summary month={month} />
          </p>
        )}
        <ul className="calendar">
          {[5, 6, 7, 8, 9, 10, 11].map((day) => (
            <li key={`weekday-${String(day)}`} className="weekday" aria-hidden="true">
              {weekdays.format(new Date(Date.UTC(2024, 1, day)))}
            </li>
          ))}
          {monthCells(month).map((cell, index) => {
            if (cell === null) {
              return <li key={`blank-${String(index)}`} aria-hidden="true" />;
            }
            const label = dayLabel(cell.state);
            return (
              <li key={cell.day} className={cell.state}>
                {cell.day}
                {label !== null && <span className="visually-hidden">, {label}</span>}
              </li>
            );
          })}
        </ul>
        <div className="legend" aria-hidden="true">
          <span>
            <i className="was" />
            {t("visits.present")}
          </span>
          <span>
            <i className="miss" />
            {t("visits.absent")}
          </span>
          <span>
            <i className="plan" />
            {t("visits.planned")}
          </span>
        </div>
      </section>
    </>
  );
}
