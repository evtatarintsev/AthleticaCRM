import {
  CalendarDaysIcon,
  ChartColumnIcon,
  WorkflowIcon,
  WalletIcon,
  CheckSquareIcon,
  HomeIcon,
  IdCardIcon,
  InboxIcon,
  SettingsIcon,
  UsersIcon,
  UsersRoundIcon,
  type LucideIcon,
} from "lucide-react";
import type { ru } from "@/i18n/ru";

/** Раздел приложения в основной навигации. */
export type SectionId =
  | "home"
  | "schedule"
  | "clients"
  | "inbox"
  | "groups"
  | "employees"
  | "tasks"
  | "settings"
  | "finance"
  | "reports"
  | "businessProcesses";

/** Пункт основной навигации. */
export interface Section {
  /** Идентификатор раздела. */
  readonly id: SectionId;
  /** Путь раздела в веб-клиенте. */
  readonly path: string;
  /** Ключ подписи в словаре. */
  readonly label: keyof typeof ru;
  /** Иконка пункта. */
  readonly icon: LucideIcon;
}

/** Разделы в порядке показа в навигации. */
export const sections: readonly Section[] = [
  { id: "home", path: "/", label: "nav.home", icon: HomeIcon },
  { id: "schedule", path: "/schedule", label: "nav.schedule", icon: CalendarDaysIcon },
  { id: "clients", path: "/clients", label: "nav.clients", icon: UsersIcon },
  { id: "inbox", path: "/inbox", label: "nav.inbox", icon: InboxIcon },
  { id: "groups", path: "/groups", label: "nav.groups", icon: UsersRoundIcon },
  { id: "employees", path: "/employees", label: "nav.employees", icon: IdCardIcon },
  { id: "tasks", path: "/tasks", label: "nav.tasks", icon: CheckSquareIcon },
  { id: "finance", path: "/finance", label: "nav.finance", icon: WalletIcon },
  { id: "reports", path: "/reports", label: "nav.reports", icon: ChartColumnIcon },
  {
    id: "businessProcesses",
    path: "/business-processes",
    label: "nav.businessProcesses",
    icon: WorkflowIcon,
  },
  { id: "settings", path: "/settings", label: "nav.settings", icon: SettingsIcon },
];

/**
 * Раздел, к которому относится путь [pathname] веб-клиента:
 * `/clients/…` → `clients`. Главная — только сам `/`.
 */
export function sectionOf(pathname: string): SectionId | null {
  const section = sections.find((s) =>
    s.path === "/" ? pathname === "/" : pathname === s.path || pathname.startsWith(`${s.path}/`),
  );
  return section?.id ?? null;
}
