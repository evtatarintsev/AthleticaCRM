import { useCallback } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import type {
  ClientAppMembershipSchema,
  ClientAppMembershipsResponse,
  ClientAppProfileSchema,
} from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { Failure } from "../ui/Failure";
import { useLoaded } from "../ui/useLoaded";

/**
 * Абонемент действует или ждёт активации — показывается среди текущих, а не в истории. Закончившийся,
 * но ещё не закрытый сотрудником активный абонемент для клиента уже история.
 */
function isCurrent(membership: ClientAppMembershipSchema) {
  return (membership.state === "ACTIVE" && !membership.ended) || membership.state === "INACTIVE";
}

/**
 * Формат дня без времени на языке [locale]: дата приходит без часового пояса, поэтому
 * форматируется в UTC — иначе западнее UTC она сдвинулась бы на день.
 */
function dayFormat(locale: string) {
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", timeZone: "UTC" });
}

/** Абонементы профиля [profile] через [api]. */
function useMemberships(api: CabinetApi, profile: ClientAppProfileSchema) {
  const { orgId, clientId } = profile;
  return useLoaded<ClientAppMembershipsResponse>(
    useCallback(
      () => api.call("client-app/memberships", { orgId, clientId }),
      [api, orgId, clientId],
    ),
  );
}

/** Название абонемента [membership] и жёлтая метка «Заканчивается». */
function Title({ membership }: { membership: ClientAppMembershipSchema }) {
  const { t } = useI18n();
  return (
    <span className="split">
      <strong>{membership.name}</strong>
      {membership.endingSoon.length > 0 && (
        <span className="tag warning">{t("memberships.endingSoon")}</span>
      )}
    </span>
  );
}

/** Полоса остатка занятий [membership]; у безлимита её нет. */
function Progress({ membership }: { membership: ClientAppMembershipSchema }) {
  const { sessionsTotal, sessionsRemaining } = membership;
  if (sessionsTotal === null || sessionsRemaining === null || sessionsTotal === 0) {
    return null;
  }
  return (
    <span className="progress" aria-hidden="true">
      <span
        style={{ width: `${String(Math.round((sessionsRemaining / sessionsTotal) * 100))}%` }}
      />
    </span>
  );
}

/** Остаток, срок, заморозка и состояние абонемента [membership] — строки под названием. */
function Details({ membership }: { membership: ClientAppMembershipSchema }) {
  const { t, locale } = useI18n();
  const days = dayFormat(locale);
  const day = (date: string) => days.format(new Date(date));
  const sessions =
    membership.sessionsTotal === null || membership.sessionsRemaining === null
      ? t("memberships.unlimited")
      : t("memberships.left", {
          left: membership.sessionsRemaining,
          total: membership.sessionsTotal,
        });
  return (
    <>
      <span className="muted">
        {sessions}
        {membership.state === "ACTIVE" &&
          !membership.ended &&
          membership.endDate !== null &&
          `, ${t("memberships.until", { date: day(membership.endDate) })}`}
      </span>
      {membership.freeze !== null && (
        <span className="muted">
          {t("memberships.frozen", {
            from: day(membership.freeze.startDate),
            to: day(membership.freeze.endDate),
          })}
        </span>
      )}
      {membership.state === "INACTIVE" && (
        <span className="muted">
          {membership.activateOn === null
            ? t("memberships.startsOnVisit")
            : t("memberships.startsOn", { date: day(membership.activateOn) })}
        </span>
      )}
      {membership.state === "ACTIVE" && membership.ended && (
        <span className="muted">{t("memberships.ended")}</span>
      )}
      {membership.state === "CLOSED" && membership.closedOn !== null && (
        <span className="muted">
          {t("memberships.closedOn", { date: day(membership.closedOn) })}
        </span>
      )}
      {membership.state === "REVOKED" && <span className="muted">{t("memberships.revoked")}</span>}
    </>
  );
}

/**
 * Карточка текущего абонемента профиля [profile] на главной, загруженного через [api]: действующий,
 * иначе неактивированный; без них — «действующих нет»; без абонементов вовсе карточка скрыта.
 * [onOpen] — открыть «Абонемент и оплата».
 */
export function MembershipBlock({
  api,
  profile,
  onOpen,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  onOpen: () => void;
}) {
  const { t } = useI18n();
  const { state, reload } = useMemberships(api, profile);
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      break;
  }
  const all = state.value.memberships;
  const current =
    all.find((it) => it.state === "ACTIVE" && !it.ended) ??
    all.find((it) => it.state === "INACTIVE");
  if (all.length === 0) {
    return null;
  }
  return (
    <button type="button" className="card" onClick={onOpen}>
      {current === undefined ? (
        <span className="muted">{t("memberships.none")}</span>
      ) : (
        <>
          <Title membership={current} />
          <Progress membership={current} />
          <Details membership={current} />
        </>
      )}
    </button>
  );
}

/** Карточка абонемента [membership] с раскрываемыми списаниями. */
function Membership({ membership }: { membership: ClientAppMembershipSchema }) {
  const { t, locale } = useI18n();
  const days = dayFormat(locale);
  return (
    <li className="card">
      <Title membership={membership} />
      <Progress membership={membership} />
      <Details membership={membership} />
      <details>
        <summary>{t("memberships.debits", { count: membership.debits.length })}</summary>
        {membership.debits.length === 0 ? (
          <p className="muted">{t("memberships.noDebits")}</p>
        ) : (
          <ul className="debits">
            {membership.debits.map((it) => (
              <li key={it.sessionId}>
                <span>{days.format(new Date(it.sessionDate))}</span>
                {it.groupName !== null && <span className="muted">{it.groupName}</span>}
              </li>
            ))}
          </ul>
        )}
      </details>
    </li>
  );
}

/**
 * Абонементы профиля [profile] в «Абонемент и оплата» через [api]: текущие карточками, затем прошлые;
 * у каждого — списания. Без абонементов вовсе ничего не показывается.
 */
export function MembershipCards({
  api,
  profile,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
}) {
  const { t } = useI18n();
  const { state, reload } = useMemberships(api, profile);
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      break;
  }
  const all = state.value.memberships;
  if (all.length === 0) {
    return null;
  }
  const current = all.filter(isCurrent);
  const past = all.filter((it) => !isCurrent(it));
  return (
    <>
      {current.length === 0 ? (
        <p className="card muted">{t("memberships.none")}</p>
      ) : (
        <ul className="group">
          {current.map((it) => (
            <Membership key={it.id} membership={it} />
          ))}
        </ul>
      )}
      {past.length > 0 && (
        <>
          <h2 className="section-title">{t("memberships.past")}</h2>
          <ul className="group">
            {past.map((it) => (
              <Membership key={it.id} membership={it} />
            ))}
          </ul>
        </>
      )}
    </>
  );
}
