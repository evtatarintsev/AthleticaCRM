import { useState, type ReactNode } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import { errorText } from "../api/errorText";
import { useI18n } from "../i18n/context";
import {
  BellIcon,
  CalendarCheckIcon,
  ChevronRightIcon,
  DeviceMobileIcon,
  LogoutIcon,
  ShieldLockIcon,
  UsersIcon,
} from "../ui/icons";

/** Строка-кнопка «Ещё» со значком [icon], текстом [label] и шевроном; [danger] — красная. */
function Row({
  icon,
  label,
  onClick,
  danger = false,
  disabled = false,
}: {
  icon: ReactNode;
  label: string;
  onClick: () => void;
  danger?: boolean;
  disabled?: boolean;
}) {
  return (
    <li>
      <button
        type="button"
        className={`list-row${danger ? " danger-row" : ""}`}
        disabled={disabled}
        onClick={onClick}
      >
        <span className="ri">{icon}</span>
        <span>{label}</span>
        {!danger && <ChevronRightIcon />}
      </button>
    </li>
  );
}

/** Некликабельная строка «Ещё» со значком [icon], текстом [label] и пометкой [note]. */
function InactiveRow({ icon, label, note }: { icon: ReactNode; label: string; note: string }) {
  return (
    <li className="list-row inactive">
      <span className="ri">{icon}</span>
      <span>{label}</span>
      <span className="muted">{note}</span>
    </li>
  );
}

/**
 * Раздел «Ещё»: посещения [onVisits], пока не работающие «Дети и организации» и «Уведомления»,
 * «Устройства и вход» [onDevices], политика [onPolicy] и выход через [api]; [onSignedOut] — вышли.
 */
export function More({
  api,
  onVisits,
  onDevices,
  onPolicy,
  onSignedOut,
}: {
  api: CabinetApi;
  onVisits: () => void;
  onDevices: () => void;
  onPolicy: () => void;
  onSignedOut: () => void;
}) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  /** Выход из кабинета в этом браузере. */
  async function logout() {
    setBusy(true);
    setError(null);
    const result = await api.call("client-app/auth/logout");
    setBusy(false);
    if (result.ok) {
      onSignedOut();
    } else {
      setError(errorText(result.error, t));
    }
  }

  return (
    <>
      <h1>{t("more.title")}</h1>
      <ul className="list">
        <Row icon={<CalendarCheckIcon />} label={t("more.visits")} onClick={onVisits} />
      </ul>
      <ul className="list">
        <InactiveRow icon={<UsersIcon />} label={t("more.profiles")} note={t("more.soon")} />
        <InactiveRow icon={<BellIcon />} label={t("more.notifications")} note={t("more.soon")} />
        <Row icon={<DeviceMobileIcon />} label={t("more.devices")} onClick={onDevices} />
      </ul>
      <ul className="list">
        <Row icon={<ShieldLockIcon />} label={t("more.policy")} onClick={onPolicy} />
        <Row
          icon={<LogoutIcon />}
          label={t("more.logout")}
          danger
          disabled={busy}
          onClick={() => void logout()}
        />
      </ul>
      {error !== null && <p role="alert">{error}</p>}
    </>
  );
}
