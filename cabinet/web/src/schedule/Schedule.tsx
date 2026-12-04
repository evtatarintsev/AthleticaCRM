import { useCallback, useState } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import { errorText } from "../api/errorText";
import {
  LocalDateSchema,
  type ClientAppProfileSchema,
  type ClientAppScheduleResponse,
  type ClientAppScheduleSessionSchema,
  type LocalDate,
  type LocalTime,
} from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import type { ru } from "../i18n/ru";
import type { Translate } from "../i18n/messages";
import { Failure } from "../ui/Failure";
import { ChevronLeftIcon, ChevronRightIcon } from "../ui/icons";
import { useLoaded, type Loaded } from "../ui/useLoaded";

/** Дата [date], сдвинутая на [days] дней; считается в UTC, чтобы пояс браузера не сдвигал день. */
function shiftDate(date: LocalDate, days: number): LocalDate {
  const shifted = new Date(`${date}T00:00:00Z`);
  shifted.setUTCDate(shifted.getUTCDate() + days);
  return LocalDateSchema.parse(shifted.toISOString().slice(0, 10));
}

/** Время [time] без секунд: `10:00`. */
function hhmm(time: LocalTime) {
  return time.slice(0, 5);
}

/**
 * Заголовок дня [date] на языке [locale]: «Сегодня, 20 ноября» для [today], иначе «Вторник, 17 ноября».
 * Дата без пояса форматируется в UTC.
 */
function dayTitle(date: LocalDate, today: LocalDate, locale: string, t: Translate<typeof ru>) {
  const day = new Date(date);
  const dayMonth = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "long",
    timeZone: "UTC",
  }).format(day);
  if (date === today) {
    return t("schedule.today", { date: dayMonth });
  }
  const weekday = new Intl.DateTimeFormat(locale, { weekday: "long", timeZone: "UTC" }).format(day);
  return `${weekday.charAt(0).toUpperCase()}${weekday.slice(1)}, ${dayMonth}`;
}

/** Зал и тренеры занятия [session] одной строкой. */
function place(session: ClientAppScheduleSessionSchema) {
  return [session.hallName, ...session.coaches].join(" · ");
}

/**
 * Карточка ближайшего занятия профиля [profile] на главной, загруженного через [api]: переход
 * морского цвета, день и время, группа, зал и тренер, метка «Вы предупредили клуб». Кнопок нет:
 * вся карточка открывает расписание [onOpen] на неделе занятия; без занятия — на текущей неделе.
 */
export function NextSessionBlock({
  api,
  profile,
  onOpen,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  onOpen: (date: LocalDate | null) => void;
}) {
  const { t, locale } = useI18n();
  const { orgId, clientId } = profile;
  const { state, reload } = useLoaded<ClientAppScheduleResponse>(
    useCallback(() => api.call("client-app/schedule", { orgId, clientId }), [api, orgId, clientId]),
  );
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      break;
  }
  const { next, today } = state.value;
  if (next === null) {
    return (
      <button
        type="button"
        className="card"
        onClick={() => {
          onOpen(null);
        }}
      >
        <h2>{t("schedule.next")}</h2>
        <span className="muted">{t("schedule.noNext")}</span>
      </button>
    );
  }
  return (
    <button
      type="button"
      className="next"
      onClick={() => {
        onOpen(next.date);
      }}
    >
      <span className="eyebrow">{t("schedule.next")}</span>
      <strong>
        {dayTitle(next.date, today, locale, t)}, {hhmm(next.startTime)}
      </strong>
      <span>{[next.groupName, place(next)].filter((it) => it !== null).join(" · ")}</span>
      {next.absenceNoticeAt !== null && <span className="tag">{t("schedule.notified")}</span>}
    </button>
  );
}

/** Метки занятия [session]: отмена, перенос с прежним временем, проведение, предупреждение. */
function Marks({ session, today }: { session: ClientAppScheduleSessionSchema; today: LocalDate }) {
  const { t, locale } = useI18n();
  const moved = session.movedFrom;
  return (
    <>
      {session.status === "CANCELLED" && (
        <span className="tag danger">{t("schedule.cancelled")}</span>
      )}
      {moved !== null && (
        <span className="tag warning">
          {moved.date === session.date
            ? t("schedule.movedFrom", { from: hhmm(moved.startTime) })
            : t("schedule.movedFrom", {
                from: `${dayTitle(moved.date, today, locale, t)}, ${hhmm(moved.startTime)}`,
              })}
        </span>
      )}
      {session.status === "COMPLETED" && <span className="tag">{t("schedule.completed")}</span>}
      {session.absenceNoticeAt !== null && <span className="tag">{t("schedule.notified")}</span>}
    </>
  );
}

/**
 * Раздел «Расписание» профиля [profile] через [api]: неделя со стрелками и все занятия недели списком
 * с заголовками дней; «Не придём» / отмена предупреждения у запланированных и ещё не начавшихся.
 * [initialDate] — день недели, которую открыть первой (`null` — текущая неделя).
 */
export function Schedule({
  api,
  profile,
  initialDate,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  initialDate: LocalDate | null;
}) {
  const { t, locale } = useI18n();
  const { orgId, clientId } = profile;
  const [weekOf, setWeekOf] = useState<LocalDate | null>(initialDate);
  const [busyOn, setBusyOn] = useState<Loaded<ClientAppScheduleResponse> | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { state, reload } = useLoaded<ClientAppScheduleResponse>(
    useCallback(
      () => api.call("client-app/schedule", { orgId, clientId, weekOf }),
      [api, orgId, clientId, weekOf],
    ),
  );

  const busy = busyOn !== null && busyOn === state;

  /**
   * «Не придём» или отмена предупреждения действием [path] по занятию [session]. Кнопки заблокированы,
   * пока не придёт обновлённое расписание: занятость привязана к состоянию загрузки на момент нажатия.
   */
  async function notice(
    path: "client-app/absence-notices/create" | "client-app/absence-notices/cancel",
    session: ClientAppScheduleSessionSchema,
  ) {
    setBusyOn(state);
    setError(null);
    const result = await api.call(path, { orgId, clientId, sessionId: session.sessionId });
    if (result.ok) {
      reload();
    } else {
      setBusyOn(null);
      setError(errorText(result.error, t));
    }
  }

  const title = <h1>{t("schedule.title")}</h1>;
  switch (state.kind) {
    case "loading":
      return (
        <>
          {title}
          <p className="muted">{t("app.loading")}</p>
        </>
      );
    case "failed":
      return (
        <>
          {title}
          <Failure message={state.message} onRetry={reload} />
        </>
      );
    case "ready":
      break;
  }
  const week = state.value;
  const range = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", timeZone: "UTC" });
  const dates = [...new Set(week.sessions.map((it) => it.date))];
  return (
    <>
      {title}
      <div className="week">
        <button
          type="button"
          className="round"
          aria-label={t("schedule.previous")}
          onClick={() => {
            setWeekOf((it) => shiftDate(it ?? week.weekStart, -7));
          }}
        >
          <ChevronLeftIcon />
        </button>
        <span>
          {range.format(new Date(week.weekStart))} –{" "}
          {range.format(new Date(shiftDate(week.weekStart, 6)))}
        </span>
        <button
          type="button"
          className="round"
          aria-label={t("schedule.following")}
          onClick={() => {
            setWeekOf((it) => shiftDate(it ?? week.weekStart, 7));
          }}
        >
          <ChevronRightIcon />
        </button>
      </div>
      {dates.length === 0 && <p className="muted">{t("schedule.empty")}</p>}
      {dates.map((date) => (
        <section key={date} className="group">
          <h2 className="section-title">{dayTitle(date, week.today, locale, t)}</h2>
          <ul className="group" role="list">
            {week.sessions
              .filter((it) => it.date === date)
              .map((it) => {
                const open = it.status === "SCHEDULED" && !it.hasStarted;
                const cancelled = it.status === "CANCELLED";
                return (
                  <li
                    key={it.sessionId}
                    className={`card lesson${cancelled ? " cancelled faded" : ""}${it.status === "COMPLETED" ? " faded" : ""}`}
                    aria-label={hhmm(it.startTime)}
                  >
                    <div>
                      <strong>{hhmm(it.startTime)}</strong>
                      <span className="muted">{hhmm(it.endTime)}</span>
                    </div>
                    <div>
                      {it.groupName !== null && <strong>{it.groupName}</strong>}
                      <span className="muted">{place(it)}</span>
                      <div className="tags">
                        <Marks session={it} today={week.today} />
                        {open &&
                          (it.absenceNoticeAt === null ? (
                            <button
                              type="button"
                              className="secondary"
                              disabled={busy}
                              onClick={() => void notice("client-app/absence-notices/create", it)}
                            >
                              {t("schedule.notify")}
                            </button>
                          ) : (
                            <button
                              type="button"
                              className="link"
                              disabled={busy}
                              onClick={() => void notice("client-app/absence-notices/cancel", it)}
                            >
                              {t("schedule.cancelNotice")}
                            </button>
                          ))}
                      </div>
                    </div>
                  </li>
                );
              })}
          </ul>
        </section>
      ))}
      {error !== null && <p role="alert">{error}</p>}
    </>
  );
}
