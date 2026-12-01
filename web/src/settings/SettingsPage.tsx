import { ClientCardSectionsSheet } from "@/clients/ClientCardSectionsSheet";
import { Link } from "@tanstack/react-router";
import {
  AlarmClockIcon,
  BookOpenIcon,
  Building2Icon,
  ChevronRightIcon,
  CalendarDaysIcon,
  ClipboardCheckIcon,
  DoorOpenIcon,
  FileUpIcon,
  HistoryIcon,
  KeyRoundIcon,
  LandmarkIcon,
  ListPlusIcon,
  MegaphoneIcon,
  MessagesSquareIcon,
  PanelRightOpenIcon,
  SearchIcon,
  SettingsIcon,
  SparklesIcon,
  StethoscopeIcon,
  ShieldCheckIcon,
  SmartphoneIcon,
  StoreIcon,
  TableIcon,
  TicketIcon,
  TrophyIcon,
  UserIcon,
  WalletIcon,
  type LucideIcon,
} from "lucide-react";
import { useState, type ComponentType, type ReactNode } from "react";
import type { ApiClient } from "@/api/client";
import type { UserPermission } from "@/api/generated/contracts";
import { Input } from "@/components/ui/input";
import { ChangePasswordSheet } from "@/account/ChangePasswordSheet";
import { ProfileSheet } from "@/account/ProfileSheet";
import { SwitchBranchSheet } from "@/account/SwitchBranchSheet";
import type { StaticAppPath } from "@/app/router";
import { useI18n, type PlainMessageKey } from "@/i18n/context";
import { hasPermission, useSession } from "@/query/session";
import { AssistantSettingsSheet } from "@/assistant/AssistantSettingsSheet";
import { AttendanceControlSheet } from "./attendanceControl/AttendanceControlSheet";
import { ClientAppSheet } from "./clientApp/ClientAppSheet";
import { ClientImportSheet } from "./import/ClientImportSheet";
import { CustomFieldsSheet } from "./customFields/CustomFieldsSheet";
import { branches, disciplines, halls, leadSources } from "./directories";
import { DirectorySheet } from "./directory/DirectorySheet";
import { OrgBalanceSheet } from "./org/OrgBalanceSheet";
import { OrgSettingsSheet } from "./org/OrgSettingsSheet";
import { MedicalCertificatesSheet } from "./medicalCertificates/MedicalCertificatesSheet";
import { RolesSheet } from "./roles/RolesSheet";
import { TariffsSheet } from "./tariffs/TariffsSheet";
import { ScheduleWidgetsSheet } from "./widgets/ScheduleWidgetsSheet";
import { SettingsPanelSchema, type SettingsPanel } from "./settingsSearch";

/** Куда ведёт пункт настроек. */
type SettingTarget =
  /** Страница веб-клиента. */
  | { readonly kind: "app"; readonly to: StaticAppPath }
  /** Панель поверх страницы настроек. */
  | { readonly kind: "panel"; readonly panel: SettingsPanel }
  /** Пункт-заготовка: экрана нет ни в веб-, ни в KMP-клиенте. */
  | { readonly kind: "none" };

/** Пункт настроек. */
interface SettingItem {
  readonly title: PlainMessageKey;
  readonly subtitle: PlainMessageKey;
  /** Ключевые слова для поиска: не показываются, но находят пункт по словам, которых нет в заголовке. */
  readonly keywords: PlainMessageKey;
  readonly icon: LucideIcon;
  readonly target: SettingTarget;
  /** Право, без которого пункт скрыт, а его панель не открывается. */
  readonly permission?: UserPermission;
}

/** Раздел настроек с заголовком [label]. */
interface SettingSection {
  readonly label: PlainMessageKey;
  readonly items: readonly SettingItem[];
}

/** Страница веб-клиента [to]. */
const app = (to: StaticAppPath): SettingTarget => ({ kind: "app", to });

/** Панель [panel] поверх страницы настроек. */
const panel = (panel: SettingsPanel): SettingTarget => ({ kind: "panel", panel });

/** Пункт без экрана. */
const none: SettingTarget = { kind: "none" };

/** Разделы и пункты в том же порядке, что в KMP-клиенте. */
const SETTINGS: readonly SettingSection[] = [
  {
    label: "settings.sectionUser",
    items: [
      {
        title: "settings.itemEditProfile",
        subtitle: "settings.itemEditProfileSubtitle",
        keywords: "settings.itemEditProfileKeywords",
        icon: UserIcon,
        target: panel("edit-profile"),
      },
      {
        title: "settings.itemSwitchBranch",
        subtitle: "settings.itemSwitchBranchSubtitle",
        keywords: "settings.itemSwitchBranchKeywords",
        icon: StoreIcon,
        target: panel("switch-branch"),
      },
      {
        title: "settings.itemChangePassword",
        subtitle: "settings.itemChangePasswordSubtitle",
        keywords: "settings.itemChangePasswordKeywords",
        icon: KeyRoundIcon,
        target: panel("change-password"),
      },
    ],
  },
  {
    label: "settings.sectionBasic",
    items: [
      {
        title: "settings.itemBasicSettings",
        subtitle: "settings.itemBasicSettingsSubtitle",
        keywords: "settings.itemBasicSettingsKeywords",
        icon: SettingsIcon,
        target: panel("basic"),
      },
      {
        title: "settings.itemOrgBalance",
        subtitle: "settings.itemOrgBalanceSubtitle",
        keywords: "settings.itemOrgBalanceKeywords",
        icon: WalletIcon,
        target: panel("org-balance"),
      },
      {
        title: "settings.itemBranches",
        subtitle: "settings.itemBranchesSubtitle",
        keywords: "settings.itemBranchesKeywords",
        icon: Building2Icon,
        target: panel("branches"),
      },
      {
        title: "settings.itemDisciplines",
        subtitle: "settings.itemDisciplinesSubtitle",
        keywords: "settings.itemDisciplinesKeywords",
        icon: TrophyIcon,
        target: panel("disciplines"),
      },
      {
        title: "settings.itemHalls",
        subtitle: "settings.itemHallsSubtitle",
        keywords: "settings.itemHallsKeywords",
        icon: DoorOpenIcon,
        target: panel("halls"),
      },
      {
        title: "settings.itemRanks",
        subtitle: "settings.itemRanksSubtitle",
        keywords: "settings.itemRanksKeywords",
        icon: BookOpenIcon,
        target: none,
      },
    ],
  },
  {
    label: "settings.sectionStaff",
    items: [
      {
        title: "settings.itemActivityLog",
        subtitle: "settings.itemActivityLogSubtitle",
        keywords: "settings.itemActivityLogKeywords",
        icon: HistoryIcon,
        target: app("/settings/activity-log"),
      },
      {
        title: "settings.itemRoles",
        subtitle: "settings.itemRolesSubtitle",
        keywords: "settings.itemRolesKeywords",
        icon: ShieldCheckIcon,
        target: panel("roles"),
      },
    ],
  },
  {
    label: "settings.sectionClients",
    items: [
      {
        title: "clientOverview.settingsTitle",
        subtitle: "clientOverview.sectionsHint",
        keywords: "settings.itemClientCardKeywords",
        icon: TableIcon,
        target: panel("client-card"),
      },
      {
        title: "settings.itemClientDisplay",
        subtitle: "settings.itemClientDisplaySubtitle",
        keywords: "settings.itemClientDisplayKeywords",
        icon: TableIcon,
        target: none,
      },
      {
        title: "settings.itemClientSources",
        subtitle: "settings.itemClientSourcesSubtitle",
        keywords: "settings.itemClientSourcesKeywords",
        icon: MegaphoneIcon,
        target: panel("client-sources"),
      },
      {
        title: "settings.itemClientAdditionalAttributes",
        subtitle: "settings.itemClientAdditionalAttributesSubtitle",
        keywords: "settings.itemClientAdditionalAttributesKeywords",
        icon: ListPlusIcon,
        target: panel("client-additional-attributes"),
      },
      {
        title: "settings.itemMedicalCertificates",
        subtitle: "settings.itemMedicalCertificatesSubtitle",
        keywords: "settings.itemMedicalCertificatesKeywords",
        icon: StethoscopeIcon,
        target: panel("medical-certificates"),
      },
      {
        title: "settings.itemClientImport",
        subtitle: "settings.itemClientImportSubtitle",
        keywords: "settings.itemClientImportKeywords",
        icon: FileUpIcon,
        target: panel("client-import"),
      },
    ],
  },
  {
    label: "settings.sectionClasses",
    items: [
      {
        title: "settings.itemAttendance",
        subtitle: "settings.itemAttendanceSubtitle",
        keywords: "settings.itemAttendanceKeywords",
        icon: ClipboardCheckIcon,
        target: none,
      },
      {
        title: "settings.itemAttendanceControl",
        subtitle: "settings.itemAttendanceControlSubtitle",
        keywords: "settings.itemAttendanceControlKeywords",
        icon: AlarmClockIcon,
        target: panel("attendance-control"),
      },
      {
        title: "settings.itemSubscriptionTemplates",
        subtitle: "settings.itemSubscriptionTemplatesSubtitle",
        keywords: "settings.itemSubscriptionTemplatesKeywords",
        icon: TicketIcon,
        target: panel("tariffs"),
      },
    ],
  },
  {
    label: "settings.sectionFinance",
    items: [
      {
        title: "settings.itemCashboxes",
        subtitle: "settings.itemCashboxesSubtitle",
        keywords: "settings.itemCashboxesKeywords",
        icon: LandmarkIcon,
        target: none,
      },
    ],
  },
  {
    label: "settings.sectionIntegrations",
    items: [
      {
        title: "assistant.title",
        subtitle: "assistant.settingsSubtitle",
        keywords: "settings.itemAssistantKeywords",
        icon: SparklesIcon,
        target: panel("assistant"),
      },
      {
        title: "settings.itemChannels",
        subtitle: "settings.itemChannelsSubtitle",
        keywords: "settings.itemChannelsKeywords",
        icon: MessagesSquareIcon,
        target: app("/settings/channels"),
      },
      {
        title: "settings.itemClientApp",
        subtitle: "settings.itemClientAppSubtitle",
        keywords: "settings.itemClientAppKeywords",
        icon: SmartphoneIcon,
        target: panel("client-app"),
        permission: "CAN_MANAGE_CLIENT_APP",
      },
      {
        title: "settings.itemScheduleWidgets",
        subtitle: "settings.itemScheduleWidgetsSubtitle",
        keywords: "settings.itemScheduleWidgetsKeywords",
        icon: CalendarDaysIcon,
        target: panel("schedule-widgets"),
        permission: "CAN_MANAGE_WIDGETS",
      },
    ],
  },
];

/** Свойства панели настроек. */
interface SettingsSheetProps {
  readonly api: ApiClient;
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
}

/** Панель для каждого пункта настроек, открываемого поверх страницы. */
const SHEETS: Readonly<Record<SettingsPanel, ComponentType<SettingsSheetProps>>> = {
  "edit-profile": ProfileSheet,
  "switch-branch": SwitchBranchSheet,
  "change-password": ChangePasswordSheet,
  basic: OrgSettingsSheet,
  assistant: AssistantSettingsSheet,
  "org-balance": OrgBalanceSheet,
  branches: (props) => <DirectorySheet {...props} definition={branches} />,
  disciplines: (props) => <DirectorySheet {...props} definition={disciplines} />,
  halls: (props) => <DirectorySheet {...props} definition={halls} />,
  roles: RolesSheet,
  "client-sources": (props) => <DirectorySheet {...props} definition={leadSources} />,
  "client-additional-attributes": CustomFieldsSheet,
  "client-import": ClientImportSheet,
  tariffs: TariffsSheet,
  "attendance-control": AttendanceControlSheet,
  "client-card": ClientCardSectionsSheet,
  "medical-certificates": MedicalCertificatesSheet,
  "schedule-widgets": ScheduleWidgetsSheet,
  "client-app": ClientAppSheet,
};

/** Текст [text] для сравнения при поиске: без регистра, «ё» как «е». */
function normalized(text: string): string {
  return text.toLocaleLowerCase().replaceAll("ё", "е");
}

/** Подходит ли [text] запросу [query]: каждое слово запроса — подстрока текста. */
function matchesQuery(text: string, query: string): boolean {
  const haystack = normalized(text);
  return normalized(query)
    .split(/\s+/)
    .every((word) => haystack.includes(word));
}

/**
 * Настройки: разделы и пункты как в KMP-клиенте. Пункты с готовым экраном — ссылки
 * роутера, заготовки без экрана показаны неактивной строкой. Пункты разделов «Пользователь»,
 * «Основное», «Клиенты» и роли открывают панель справа, не уходя со страницы; открытая панель
 * [panel] хранится в адресе, её смена сообщается через [onPanelChange]. Поле поиска над
 * разделами оставляет пункты, чьи заголовок, подзаголовок или ключевые слова подходят запросу.
 */
export function SettingsPage({
  api,
  panel,
  onPanelChange,
}: {
  api: ApiClient;
  panel: SettingsPanel | undefined;
  onPanelChange: (panel: SettingsPanel | undefined) => void;
}) {
  const { t } = useI18n();
  const session = useSession(api);
  const [query, setQuery] = useState("");
  const allowed = (item: SettingItem) =>
    item.permission === undefined || hasPermission(session, item.permission);
  const found = (item: SettingItem) =>
    matchesQuery(`${t(item.title)} ${t(item.subtitle)} ${t(item.keywords)}`, query.trim());
  const sections = SETTINGS.map((section) => ({
    ...section,
    items: section.items.filter((item) => allowed(item) && found(item)),
  })).filter((section) => section.items.length > 0);
  const forbiddenPanels = new Set(
    SETTINGS.flatMap((section) => section.items)
      .filter((item) => !allowed(item))
      .flatMap((item) => (item.target.kind === "panel" ? [item.target.panel] : [])),
  );
  return (
    <section className="max-w-3xl space-y-8">
      <h1 className="text-2xl font-semibold tracking-tight">{t("settings.title")}</h1>
      <div className="relative">
        <SearchIcon
          aria-hidden
          className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
        />
        <Input
          type="search"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setQuery("");
            }
          }}
          placeholder={t("settings.search")}
          aria-label={t("settings.search")}
          className="pl-9"
        />
      </div>
      {sections.length === 0 && (
        <p className="py-12 text-center text-muted-foreground">
          {t("settings.searchNoResults", { query: query.trim() })}
        </p>
      )}
      {sections.map((section) => (
        <section key={section.label} className="space-y-2">
          <h2 className="px-1 text-sm font-medium text-muted-foreground">{t(section.label)}</h2>
          <ul className="divide-y rounded-lg border bg-card">
            {section.items.map((item) => (
              <li key={item.title}>
                <SettingRow item={item} />
              </li>
            ))}
          </ul>
        </section>
      ))}
      {SettingsPanelSchema.options
        .filter((target) => !forbiddenPanels.has(target))
        .map((target) => {
          const Sheet = SHEETS[target];
          return (
            <Sheet
              key={target}
              api={api}
              open={panel === target}
              onOpenChange={(open) => {
                onPanelChange(open ? target : undefined);
              }}
            />
          );
        })}
    </section>
  );
}

/** Строка пункта [item]: ссылка роутера или неактивная строка-заготовка. */
function SettingRow({ item }: { item: SettingItem }) {
  const { t } = useI18n();
  const Icon = item.icon;
  const className =
    "flex items-center gap-3 px-4 py-3 outline-none transition-colors focus-visible:ring-[3px] focus-visible:ring-ring/50";
  const content = (trailing: ReactNode) => (
    <>
      <span className="grid size-9 shrink-0 place-items-center rounded-md bg-primary/10 text-primary">
        <Icon aria-hidden className="size-4" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block font-medium">{t(item.title)}</span>
        <span className="block text-sm text-muted-foreground">{t(item.subtitle)}</span>
      </span>
      {trailing}
    </>
  );
  switch (item.target.kind) {
    case "app":
      return (
        <Link to={item.target.to} className={`${className} hover:bg-accent/50`}>
          {content(<ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />)}
        </Link>
      );
    case "panel":
      return (
        <Link
          to="/settings"
          search={{ panel: item.target.panel }}
          className={`${className} hover:bg-accent/50`}
        >
          {content(<PanelRightOpenIcon aria-hidden className="size-4 text-muted-foreground" />)}
        </Link>
      );
    case "none":
      return (
        <div className={`${className} opacity-60`}>
          {content(<span className="text-xs text-muted-foreground">{t("settings.soon")}</span>)}
        </div>
      );
  }
}
