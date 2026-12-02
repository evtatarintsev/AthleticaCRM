/*
 * Значки Tabler Icons (https://tabler.io/icons) — MIT License, Copyright (c) 2020-2024 Paweł Kuna.
 * Перенесены только нужные кабинету: исходные контуры значков в сетке 24×24.
 */
import type { DevicePlatform } from "../api/generated/contracts";

/** Значок из контуров [paths]; декоративный — подпись даёт кнопка или текст рядом. */
function Icon({ paths }: { paths: readonly string[] }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {paths.map((d) => (
        <path key={d} d={d} />
      ))}
    </svg>
  );
}

/** Дом — «Главная». */
export function HomeIcon() {
  return (
    <Icon
      paths={[
        "M5 12l-2 0l9 -9l9 9l-2 0",
        "M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2 -2v-7",
        "M9 21v-6a2 2 0 0 1 2 -2h2a2 2 0 0 1 2 2v6",
      ]}
    />
  );
}

/** Календарь — «Расписание». */
export function CalendarIcon() {
  return (
    <Icon
      paths={[
        "M4 7a2 2 0 0 1 2 -2h12a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-12z",
        "M16 3v4",
        "M8 3v4",
        "M4 11h16",
        "M11 15h1",
        "M12 15v3",
      ]}
    />
  );
}

/** Календарь с галочкой — посещения. */
export function CalendarCheckIcon() {
  return (
    <Icon
      paths={[
        "M11.5 21h-5.5a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2h12a2 2 0 0 1 2 2v6",
        "M16 3v4",
        "M8 3v4",
        "M4 11h16",
        "M15 19l2 2l4 -4",
      ]}
    />
  );
}

/** Кошелёк — «Абонемент и оплата». */
export function WalletIcon() {
  return (
    <Icon
      paths={[
        "M17 8v-3a1 1 0 0 0 -1 -1h-10a2 2 0 0 0 0 4h12a1 1 0 0 1 1 1v3m0 4v3a1 1 0 0 1 -1 1h-12a2 2 0 0 1 -2 -2v-12",
        "M20 12v4h-4a2 2 0 0 1 0 -4h4",
      ]}
    />
  );
}

/** Сообщение — «Чат». */
export function MessageIcon() {
  return (
    <Icon
      paths={[
        "M8 9h8",
        "M8 13h6",
        "M18 4a3 3 0 0 1 3 3v8a3 3 0 0 1 -3 3h-5l-5 3v-3h-2a3 3 0 0 1 -3 -3v-8a3 3 0 0 1 3 -3h12z",
      ]}
    />
  );
}

/** Три точки — «Ещё». */
export function DotsIcon() {
  return (
    <Icon
      paths={[
        "M5 12m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
        "M12 12m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
        "M19 12m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
      ]}
    />
  );
}

/** Шеврон влево — назад, предыдущий период. */
export function ChevronLeftIcon() {
  return <Icon paths={["M15 6l-6 6l6 6"]} />;
}

/** Шеврон вправо — следующий период, переход. */
export function ChevronRightIcon() {
  return <Icon paths={["M9 6l6 6l-6 6"]} />;
}

/** Шеврон вниз — выбор профиля. */
export function ChevronDownIcon() {
  return <Icon paths={["M6 9l6 6l6 -6"]} />;
}

/** Крестик — завершить сеанс. */
export function CloseIcon() {
  return <Icon paths={["M18 6l-12 12", "M6 6l12 12"]} />;
}

/** Выход. */
export function LogoutIcon() {
  return (
    <Icon
      paths={[
        "M14 8v-2a2 2 0 0 0 -2 -2h-7a2 2 0 0 0 -2 2v12a2 2 0 0 0 2 2h7a2 2 0 0 0 2 -2v-2",
        "M9 12h12l-3 -3",
        "M18 15l3 -3",
      ]}
    />
  );
}

/** Пользователи — дети и организации. */
export function UsersIcon() {
  return (
    <Icon
      paths={[
        "M9 7m-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        "M3 21v-2a4 4 0 0 1 4 -4h4a4 4 0 0 1 4 4v2",
        "M16 3.13a4 4 0 0 1 0 7.75",
        "M21 21v-2a4 4 0 0 0 -3 -3.85",
      ]}
    />
  );
}

/** Колокольчик — уведомления. */
export function BellIcon() {
  return (
    <Icon
      paths={[
        "M10 5a2 2 0 1 1 4 0a7 7 0 0 1 4 6v3a4 4 0 0 0 2 3h-16a4 4 0 0 0 2 -3v-3a7 7 0 0 1 4 -6",
        "M9 17v1a3 3 0 0 0 6 0v-1",
      ]}
    />
  );
}

/** Щит с замком — политика обработки данных. */
export function ShieldLockIcon() {
  return (
    <Icon
      paths={[
        "M12 3a12 12 0 0 0 8.5 3a12 12 0 0 1 -8.5 15a12 12 0 0 1 -8.5 -15a12 12 0 0 0 8.5 -3",
        "M12 11m-1 0a1 1 0 1 0 2 0a1 1 0 1 0 -2 0",
        "M12 12l0 2.5",
      ]}
    />
  );
}

/** Телефон. */
export function DeviceMobileIcon() {
  return (
    <Icon
      paths={[
        "M6 5a2 2 0 0 1 2 -2h8a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-14z",
        "M11 4h2",
        "M12 17v.01",
      ]}
    />
  );
}

/** Ноутбук. */
function DeviceLaptopIcon() {
  return (
    <Icon
      paths={[
        "M3 19l18 0",
        "M5 6m0 1a1 1 0 0 1 1 -1h12a1 1 0 0 1 1 1v8a1 1 0 0 1 -1 1h-12a1 1 0 0 1 -1 -1z",
      ]}
    />
  );
}

/** Монитор — неизвестное устройство. */
function DeviceDesktopIcon() {
  return (
    <Icon
      paths={[
        "M3 5a1 1 0 0 1 1 -1h16a1 1 0 0 1 1 1v10a1 1 0 0 1 -1 1h-16a1 1 0 0 1 -1 -1v-10z",
        "M7 20h10",
        "M9 16v4",
        "M15 16v4",
      ]}
    />
  );
}

/** Отправить сообщение. */
export function SendIcon() {
  return (
    <Icon
      paths={[
        "M10 14l11 -11",
        "M21 3l-6.5 18a.55 .55 0 0 1 -1 0l-3.5 -7l-7 -3.5a.55 .55 0 0 1 0 -1l18 -6.5",
      ]}
    />
  );
}

/** Значок устройства по платформе сеанса [platform]. */
export function PlatformIcon({ platform }: { platform: DevicePlatform }) {
  switch (platform) {
    case "IOS":
    case "ANDROID":
      return <DeviceMobileIcon />;
    case "MACOS":
    case "WINDOWS":
    case "LINUX":
      return <DeviceLaptopIcon />;
    case "OTHER":
      return <DeviceDesktopIcon />;
  }
}
