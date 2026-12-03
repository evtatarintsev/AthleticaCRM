import { useCallback, useState, type ReactNode } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import { errorText } from "../api/errorText";
import type {
  ClientAppBalanceResponse,
  ClientAppInvitationsResponse,
  ClientAppProfileSchema,
  ClientAppProfilesResponse,
  LocalDate,
} from "../api/generated/contracts";
import { BalanceTile } from "../balance/Balance";
import { Chat } from "../chat/Chat";
import { Devices } from "../devices/Devices";
import { useI18n } from "../i18n/context";
import { MedicalCertificateBlock } from "../medicalCertificate/MedicalCertificate";
import { MembershipBlock } from "../memberships/Memberships";
import { More } from "../more/More";
import { Payments } from "../payments/Payments";
import { Policy } from "../policy/Policy";
import { NextSessionBlock, Schedule } from "../schedule/Schedule";
import { Failure } from "../ui/Failure";
import {
  CalendarIcon,
  ChevronDownIcon,
  DotsIcon,
  HomeIcon,
  MessageIcon,
  WalletIcon,
} from "../ui/icons";
import { ScreenHead } from "../ui/ScreenHead";
import { useLoaded, type Loaded } from "../ui/useLoaded";
import { Visits, VisitsBlock } from "../visits/Visits";
import { selectedProfile, storedProfile, storeProfile, type ProfileKey } from "./selectedProfile";

/** Раздел нижнего меню. */
type Section = "home" | "schedule" | "payments" | "chat" | "more";

/** Вложенный экран поверх раздела: посещения, выбор профиля, устройства или политика. */
type Page = "visits" | "switcher" | "devices" | "policy";

/**
 * Кабинет вошедшего человека через [api]: профили аккаунта, неподключённые приглашения и разделы
 * выбранного профиля. Выбор профиля запоминается на устройстве. [onSignedOut] — сеанс этого браузера
 * завершён, нужно показать вход.
 */
export function Cabinet({ api, onSignedOut }: { api: CabinetApi; onSignedOut: () => void }) {
  const { t } = useI18n();
  const [connecting, setConnecting] = useState(false);
  const [selection, setSelection] = useState<ProfileKey | null>(storedProfile);
  const { state, reload } = useLoaded(useCallback(() => api.call("client-app/profiles"), [api]));

  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      break;
  }
  const profiles: ClientAppProfilesResponse = state.value;
  const profile = selectedProfile(profiles.profiles, selection);

  if (connecting || (profile === null && profiles.newInvitations > 0)) {
    return (
      <Invitations
        api={api}
        onBack={
          profile === null
            ? null
            : () => {
                setConnecting(false);
              }
        }
        onChanged={() => {
          setConnecting(false);
          reload();
        }}
      />
    );
  }
  if (profile === null) {
    return <p className="card">{t("profiles.empty")}</p>;
  }
  return (
    <Sections
      key={`${profile.orgId}/${profile.clientId}`}
      api={api}
      profiles={profiles}
      profile={profile}
      onSelect={(next) => {
        storeProfile(next);
        setSelection(next);
      }}
      onInvitations={() => {
        setConnecting(true);
      }}
      onSignedOut={onSignedOut}
    />
  );
}

/**
 * Разделы профиля [profile] с нижним меню. Баланс загружается здесь один раз на профиль: им пользуются
 * главная, «Абонемент и оплата» и красная точка долга на значке кошелька.
 */
function Sections({
  api,
  profiles,
  profile,
  onSelect,
  onInvitations,
  onSignedOut,
}: {
  api: CabinetApi;
  profiles: ClientAppProfilesResponse;
  profile: ClientAppProfileSchema;
  onSelect: (profile: ClientAppProfileSchema) => void;
  onInvitations: () => void;
  onSignedOut: () => void;
}) {
  const [section, setSection] = useState<Section>("home");
  const [page, setPage] = useState<Page | null>(null);
  const [scheduleDate, setScheduleDate] = useState<LocalDate | null>(null);
  const { orgId, clientId } = profile;
  const balance = useLoaded<ClientAppBalanceResponse>(
    useCallback(() => api.call("client-app/balance", { orgId, clientId }), [api, orgId, clientId]),
  );

  /** Открывает раздел [next] с начала; «Абонемент и оплата» перезагружает баланс. */
  function open(next: Section) {
    setSection(next);
    setPage(null);
    setScheduleDate(null);
    if (next === "payments") {
      balance.reload();
    }
  }

  const back = () => {
    setPage(null);
  };

  return (
    <>
      {page === null ? (
        <SectionScreen
          section={section}
          api={api}
          profiles={profiles}
          profile={profile}
          balance={balance}
          scheduleDate={scheduleDate}
          onOpen={open}
          onPage={setPage}
          onSchedule={(date) => {
            setSection("schedule");
            setScheduleDate(date);
          }}
          onSignedOut={onSignedOut}
        />
      ) : (
        <Nested
          page={page}
          api={api}
          profiles={profiles}
          profile={profile}
          onBack={back}
          onSelect={onSelect}
          onInvitations={onInvitations}
          onSignedOut={onSignedOut}
        />
      )}
      <Menu
        section={section}
        debt={balance.state.kind === "ready" && balance.state.value.balance.minorUnits < 0}
        onOpen={open}
      />
    </>
  );
}

/** Содержимое раздела [section]; параметры — как у [Sections]. */
function SectionScreen({
  section,
  api,
  profiles,
  profile,
  balance,
  scheduleDate,
  onOpen,
  onPage,
  onSchedule,
  onSignedOut,
}: {
  section: Section;
  api: CabinetApi;
  profiles: ClientAppProfilesResponse;
  profile: ClientAppProfileSchema;
  balance: { state: Loaded<ClientAppBalanceResponse>; reload: () => void };
  scheduleDate: LocalDate | null;
  onOpen: (section: Section) => void;
  onPage: (page: Page) => void;
  onSchedule: (date: LocalDate | null) => void;
  onSignedOut: () => void;
}) {
  switch (section) {
    case "home":
      return (
        <Home
          api={api}
          profiles={profiles}
          profile={profile}
          balance={balance}
          onOpen={onOpen}
          onPage={onPage}
          onSchedule={onSchedule}
        />
      );
    case "schedule":
      return (
        <Schedule
          key={scheduleDate ?? "now"}
          api={api}
          profile={profile}
          initialDate={scheduleDate}
        />
      );
    case "payments":
      return (
        <Payments api={api} profile={profile} balance={balance.state} onRetry={balance.reload} />
      );
    case "chat":
      return <Chat profile={profile} />;
    case "more":
      return (
        <More
          api={api}
          onVisits={() => {
            onPage("visits");
          }}
          onDevices={() => {
            onPage("devices");
          }}
          onPolicy={() => {
            onPage("policy");
          }}
          onSignedOut={onSignedOut}
        />
      );
  }
}

/** Вложенный экран [page] со стрелкой назад [onBack]; параметры — как у [Sections]. */
function Nested({
  page,
  api,
  profiles,
  profile,
  onBack,
  onSelect,
  onInvitations,
  onSignedOut,
}: {
  page: Page;
  api: CabinetApi;
  profiles: ClientAppProfilesResponse;
  profile: ClientAppProfileSchema;
  onBack: () => void;
  onSelect: (profile: ClientAppProfileSchema) => void;
  onInvitations: () => void;
  onSignedOut: () => void;
}) {
  switch (page) {
    case "visits":
      return <Visits api={api} profile={profile} onBack={onBack} />;
    case "devices":
      return <Devices api={api} onBack={onBack} onSignedOut={onSignedOut} />;
    case "policy":
      return <Policy api={api} onBack={onBack} />;
    case "switcher":
      return (
        <Switcher
          profiles={profiles}
          current={profile}
          onBack={onBack}
          onSelect={(next) => {
            onSelect(next);
            onBack();
          }}
          onInvitations={onInvitations}
        />
      );
  }
}

/** Пункт нижнего меню: раздел, значок и название для экранного диктора. */
const MENU: readonly {
  readonly section: Section;
  readonly icon: () => ReactNode;
  readonly label: "menu.home" | "menu.schedule" | "menu.payments" | "menu.chat" | "menu.more";
}[] = [
  { section: "home", icon: HomeIcon, label: "menu.home" },
  { section: "schedule", icon: CalendarIcon, label: "menu.schedule" },
  { section: "payments", icon: WalletIcon, label: "menu.payments" },
  { section: "chat", icon: MessageIcon, label: "menu.chat" },
  { section: "more", icon: DotsIcon, label: "menu.more" },
];

/**
 * Парящее нижнее меню из значков: активный раздел [section] — морская капсула; [debt] — красная
 * точка на кошельке, повторённая в названии пункта. [onOpen] — открыть раздел.
 */
function Menu({
  section,
  debt,
  onOpen,
}: {
  section: Section;
  debt: boolean;
  onOpen: (section: Section) => void;
}) {
  const { t } = useI18n();
  return (
    <nav className="menu" aria-label={t("menu.label")}>
      {MENU.map((it) => {
        const dot = it.section === "payments" && debt;
        return (
          <button
            key={it.section}
            type="button"
            aria-label={dot ? t("menu.paymentsDebt") : t(it.label)}
            aria-current={it.section === section ? "page" : undefined}
            onClick={() => {
              onOpen(it.section);
            }}
          >
            <it.icon />
            {dot && <span className="dot" aria-hidden="true" />}
          </button>
        );
      })}
    </nav>
  );
}

/** Инициалы имени [name]: «Иван Петров» → «ИП». */
function initials(name: string) {
  return name
    .split(/\s+/)
    .filter((it) => it !== "")
    .slice(0, 2)
    .map((it) => it.charAt(0).toUpperCase())
    .join("");
}

/**
 * Главная профиля [profile]: шапка с профилем и бейджем приглашений, ближайшее занятие, абонемент,
 * баланс из уже загруженного [balance], посещения месяца и справка. [onOpen] — раздел, [onPage] —
 * вложенный экран, [onSchedule] — расписание на неделе даты.
 */
function Home({
  api,
  profiles,
  profile,
  balance,
  onOpen,
  onPage,
  onSchedule,
}: {
  api: CabinetApi;
  profiles: ClientAppProfilesResponse;
  profile: ClientAppProfileSchema;
  balance: { state: Loaded<ClientAppBalanceResponse>; reload: () => void };
  onOpen: (section: Section) => void;
  onPage: (page: Page) => void;
  onSchedule: (date: LocalDate | null) => void;
}) {
  const { t } = useI18n();
  const payments = () => {
    onOpen("payments");
  };
  return (
    <>
      <button
        type="button"
        className="profile-chip"
        aria-label={t("profiles.switch")}
        onClick={() => {
          onPage("switcher");
        }}
      >
        <span className="avatar" aria-hidden="true">
          {initials(profile.clientName)}
        </span>
        <span>
          <strong>{profile.clientName}</strong>
          <span className="muted">{profile.orgName}</span>
        </span>
        <ChevronDownIcon />
        {profiles.newInvitations > 0 && <span className="badge">{profiles.newInvitations}</span>}
      </button>
      <div className="greeting">
        <h1>{t("home.greeting")}</h1>
        <p className="muted">{t("home.cabinetOf", { name: profile.clientName })}</p>
      </div>
      <NextSessionBlock api={api} profile={profile} onOpen={onSchedule} />
      <MembershipBlock api={api} profile={profile} onOpen={payments} />
      <div className="grid2">
        <BalanceTile state={balance.state} onRetry={balance.reload} onOpen={payments} />
        <VisitsBlock
          api={api}
          profile={profile}
          onOpen={() => {
            onPage("visits");
          }}
        />
      </div>
      <MedicalCertificateBlock api={api} profile={profile} />
    </>
  );
}

/**
 * Выбор профиля: подключённые профили [profiles] по организациям, текущий [current] отмечен,
 * и пункт «Новые приглашения» со счётчиком, если они есть. [onBack] — назад на главную.
 */
function Switcher({
  profiles,
  current,
  onBack,
  onSelect,
  onInvitations,
}: {
  profiles: ClientAppProfilesResponse;
  current: ClientAppProfileSchema;
  onBack: () => void;
  onSelect: (profile: ClientAppProfileSchema) => void;
  onInvitations: () => void;
}) {
  const { t } = useI18n();
  const orgs = [...new Set(profiles.profiles.map((it) => it.orgId))];
  return (
    <>
      <ScreenHead title={t("profiles.title")} onBack={onBack} />
      <section className="card">
        {orgs.map((orgId) => {
          const inOrg = profiles.profiles.filter((it) => it.orgId === orgId);
          return (
            <div key={orgId} className="group">
              <h2>{inOrg[0]?.orgName}</h2>
              {inOrg.map((it) => (
                <button
                  key={it.clientId}
                  type="button"
                  className="option"
                  aria-current={it.orgId === current.orgId && it.clientId === current.clientId}
                  onClick={() => {
                    onSelect(it);
                  }}
                >
                  {it.clientName}
                </button>
              ))}
            </div>
          );
        })}
        {profiles.newInvitations > 0 && (
          <button type="button" className="option" onClick={onInvitations}>
            {t("profiles.newInvitations")}
            <span className="badge">{profiles.newInvitations}</span>
          </button>
        )}
        <p className="muted">{t("profiles.isolation")}</p>
      </section>
    </>
  );
}

/**
 * «Вас пригласили»: неподключённые приглашения карточками организаций с «Подключить» и «Это не я»;
 * без данных клиентов. [onChanged] — человек ответил на приглашение; [onBack] — вернуться, если есть куда.
 */
function Invitations({
  api,
  onBack,
  onChanged,
}: {
  api: CabinetApi;
  onBack: (() => void) | null;
  onChanged: () => void;
}) {
  const { t, locale } = useI18n();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { state, reload } = useLoaded<ClientAppInvitationsResponse>(
    useCallback(() => api.call("client-app/invitations"), [api]),
  );
  const dates = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long" });

  /** Отвечает на приглашение действием [path]. */
  async function answer(
    path: "client-app/connect" | "client-app/not-me",
    orgId: ClientAppProfileSchema["orgId"],
  ) {
    setBusy(true);
    setError(null);
    const result = await api.call(path, { orgId });
    setBusy(false);
    if (result.ok) {
      onChanged();
    } else {
      setError(errorText(result.error, t));
    }
  }

  const title =
    onBack === null ? (
      <h1 className="title">{t("invitations.title")}</h1>
    ) : (
      <ScreenHead title={t("invitations.title")} onBack={onBack} />
    );
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      return (
        <div className="screen">
          {title}
          <p className="lead">{t("invitations.hint")}</p>
          {state.value.invitations.map((it) => (
            <article key={it.orgId} className="card invitation">
              <div className="org">
                <span className="avatar" aria-hidden="true">
                  {it.orgName.charAt(0)}
                </span>
                <div>
                  <h2>{it.orgName}</h2>
                  <p className="muted">
                    {t("invitations.invitedAt", { date: dates.format(new Date(it.invitedAt)) })}
                    {" · "}
                    {t("invitations.clients", { count: it.clientCount })}
                  </p>
                </div>
              </div>
              <div className="row">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void answer("client-app/connect", it.orgId)}
                >
                  {t("invitations.connect")}
                </button>
                <button
                  type="button"
                  className="secondary"
                  disabled={busy}
                  onClick={() => void answer("client-app/not-me", it.orgId)}
                >
                  {t("invitations.notMe")}
                </button>
              </div>
            </article>
          ))}
          {error !== null && <p role="alert">{error}</p>}
        </div>
      );
  }
}
