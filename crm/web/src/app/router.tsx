import type { QueryClient } from "@tanstack/react-query";
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Outlet,
  redirect,
  RouterProvider,
  useCanGoBack,
  useRouter,
  useLocation,
  type RouterHistory,
} from "@tanstack/react-router";
import { useEffect, useMemo, useState, type ReactElement } from "react";
import { z } from "zod";
import type { ApiClient } from "@/api/client";
import {
  BusinessProcessRunIdSchema,
  BusinessProcessStepIdSchema,
  ClientIdSchema,
  GroupIdSchema,
  MembershipIdSchema,
  NotificationIdSchema,
  SessionIdSchema,
  type ClientId,
  type BusinessProcessRunId,
  type GroupId,
  type NotificationId,
  type SessionId,
} from "@/api/generated/contracts";
import { createAuthApi } from "@/auth/authApi";
import { BusinessProcessDraftPage } from "@/business-processes/BusinessProcessDraftPage";
import { BusinessProcessesPage } from "@/business-processes/BusinessProcessesPage";
import { BusinessProcessRunHistoryPage } from "@/business-processes/BusinessProcessRunHistoryPage";
import { BusinessProcessRunPage } from "@/business-processes/BusinessProcessRunPage";
import { useI18n } from "@/i18n/context";
import { hasPermission, useSession } from "@/query/session";
import { PageHeader } from "@/ui/PageHeader";
import { FinancePage } from "@/finance/FinancePage";
import { FinanceSearchSchema, type FinanceSearch } from "@/finance/financeSearch";
import { ReportSearchSchema, type ReportSearch } from "@/reports/reportSearch";
import { ClientsPage } from "@/clients/ClientsPage";
import { ClientCreatePage } from "@/clients/ClientCreatePage";
import { ClientDetailPage } from "@/clients/ClientDetailPage";
import { ClientEditPage } from "@/clients/ClientEditPage";
import { ClientListSearchSchema, type ClientListSearch } from "@/clients/clientListSearch";
import { EmployeeListSearchSchema } from "@/employees/employeeSearch";
import { EmployeesPage } from "@/employees/EmployeesPage";
import { GroupsPage } from "@/groups/GroupsPage";
import { GroupDetailPage } from "@/groups/GroupDetailPage";
import { GroupListSearchSchema, type GroupListSearch } from "@/groups/groupListSearch";
import { GroupDetailSearchSchema } from "@/groups/groupOverview";
import { SchedulePage } from "@/schedule/SchedulePage";
import { ScheduleSearchSchema, type ScheduleSearch } from "@/schedule/scheduleWeek";
import { SessionDetailPage } from "@/sessions/SessionDetailPage";
import { TasksPage } from "@/tasks/TasksPage";
import { TaskListSearchSchema, type TaskListSearch } from "@/tasks/taskListSearch";
import { SettingsSearchSchema, type SettingsPanel } from "@/settings/settingsSearch";
import { ChannelsPage } from "@/settings/channels/ChannelsPage";
import { AuditLogPage } from "@/settings/audit/AuditLogPage";
import { PaymentCompletePage } from "@/settings/org/PaymentCompletePage";
import { SettingsPage } from "@/settings/SettingsPage";
import { LoginPage } from "@/auth/LoginPage";
import { LoginSearchSchema, postLoginTarget } from "@/auth/redirect";
import { SignUpPage } from "@/auth/SignUpPage";
import { ConfirmEmailPage } from "@/auth/ConfirmEmailPage";
import { ForgotPasswordPage } from "@/auth/ForgotPasswordPage";
import { ResetPasswordPage } from "@/auth/ResetPasswordPage";
import { BASE_PATH } from "@/config";
import { ApiFailure } from "@/query/apiFailure";
import { sessionQuery } from "@/query/queries";
import { HomePage } from "@/home/HomePage";
import { InboxPage } from "@/messaging/InboxPage";
import { InboxSearchSchema, type InboxSearch } from "@/messaging/inboxSearch";
import { PublicWidgetPage } from "@/widget/PublicWidgetPage";
import { AppLayout } from "./AppLayout";
import { NotificationDetailPage } from "./NotificationDetailPage";
import { NotFoundPage } from "./NotFoundPage";
import { SessionErrorPage } from "./SessionErrorPage";

/** Зависимости, доступные маршрутам через контекст роутера. */
export interface RouterContext {
  /** Клиент API. */
  readonly api: ApiClient;
  /** Кэш запросов. */
  readonly queryClient: QueryClient;
}

const rootRoute = createRootRouteWithContext<RouterContext>()({
  component: Outlet,
  notFoundComponent: NotFoundPage,
});

/**
 * Уводит пользователя с действующей сессией со страницы для гостей на [target] — путь
 * веб-клиента без базового адреса, допустимо с query. Сессию всегда проверяет запрос к серверу:
 * данные в кэше могли устареть, и проверка по ним закольцевала бы переходы между входом
 * и приложением. Если проверить сессию не удалось (её нет, сервер недоступен), страница
 * показывается как есть.
 */
async function leaveGuestPageIfAuthenticated(
  { api, queryClient }: RouterContext,
  target: string,
): Promise<void> {
  const result = await api.call("auth/me");
  if (result.ok) {
    queryClient.setQueryData(sessionQuery(api).queryKey, result.value);
    throw redirect({ href: target, replace: true });
  }
}

/** Публичная страница виджета расписания для iframe: вне раскладки CRM и без проверки сессии. */
const widgetRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/widget/$key",
  component: function WidgetRoute() {
    const { api } = widgetRoute.useRouteContext();
    const { key } = widgetRoute.useParams();
    return <PublicWidgetPage api={api} widgetKey={key} />;
  },
});

const loginRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/login",
  validateSearch: LoginSearchSchema,
  beforeLoad: async ({ context, search }) => {
    await leaveGuestPageIfAuthenticated(context, search.redirect ?? "/");
  },
  component: function LoginRoute() {
    const { api } = loginRoute.useRouteContext();
    const { redirect: target } = loginRoute.useSearch();
    const authApi = useMemo(() => createAuthApi(api), [api]);
    return (
      <LoginPage
        api={authApi}
        onAuthenticated={() => {
          window.location.assign(postLoginTarget(target));
        }}
      />
    );
  },
});

const confirmEmailRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/confirm-email",
  component: function ConfirmEmailRoute() {
    const { api } = confirmEmailRoute.useRouteContext();
    const hash = useLocation({ select: (location) => location.hash });
    const navigate = confirmEmailRoute.useNavigate();
    const incomingToken = new URLSearchParams(hash).get("token") ?? "";
    const [token, setToken] = useState(incomingToken);
    if (hash !== "" && incomingToken !== token) {
      setToken(incomingToken);
    }
    useEffect(() => {
      if (hash !== "") {
        void navigate({ hash: "", replace: true });
      }
    }, [hash, navigate]);
    return <ConfirmEmailPage key={token} api={api} token={token} />;
  },
});

const forgotPasswordRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/forgot-password",
  beforeLoad: async ({ context }) => {
    await leaveGuestPageIfAuthenticated(context, "/");
  },
  component: function ForgotPasswordRoute() {
    const { api } = forgotPasswordRoute.useRouteContext();
    return <ForgotPasswordPage api={api} />;
  },
});

/** Страница ссылки сброса: токен берётся из фрагмента и сразу убирается из адреса и истории. */
const resetPasswordRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/reset-password",
  component: function ResetPasswordRoute() {
    const { api } = resetPasswordRoute.useRouteContext();
    const hash = useLocation({ select: (location) => location.hash });
    const navigate = resetPasswordRoute.useNavigate();
    const incomingToken = new URLSearchParams(hash).get("token") ?? "";
    const [token, setToken] = useState(incomingToken);
    if (hash !== "" && incomingToken !== token) {
      setToken(incomingToken);
    }
    useEffect(() => {
      if (hash !== "") {
        void navigate({ hash: "", replace: true });
      }
    }, [hash, navigate]);
    return <ResetPasswordPage key={token} api={api} token={token} />;
  },
});

const signUpRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/sign-up",
  beforeLoad: async ({ context }) => {
    await leaveGuestPageIfAuthenticated(context, "/");
  },
  component: function SignUpRoute() {
    const { api } = signUpRoute.useRouteContext();
    const authApi = useMemo(() => createAuthApi(api), [api]);
    return (
      <SignUpPage
        api={authApi}
        onAuthenticated={() => {
          window.location.assign(postLoginTarget(undefined));
        }}
      />
    );
  },
});

/**
 * Раскладка страниц за логином. До показа проверяет сессию через `/auth/me`:
 * без сессии ведёт на вход с адресом возврата, при недоступности сервиса показывает ошибку.
 */
const appRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "app",
  beforeLoad: async ({ context: { api, queryClient }, location }) => {
    const session = sessionQuery(api);
    if (queryClient.getQueryData(session.queryKey) !== undefined) {
      return;
    }
    const result = await api.call("auth/me");
    if (result.ok) {
      queryClient.setQueryData(session.queryKey, result.value);
      return;
    }
    switch (result.error.kind) {
      case "unauthenticated":
        throw redirect({ to: "/login", search: { redirect: location.href }, replace: true });
      case "business":
      case "unavailable":
      case "contract":
        throw new ApiFailure(result.error);
    }
  },
  component: function AppRoute() {
    const { api, queryClient } = appRoute.useRouteContext();
    const navigate = appRoute.useNavigate();
    return (
      <AppLayout
        api={api}
        onLogout={async () => {
          await api.call("auth/logout");
          queryClient.clear();
          await navigate({ to: "/login", replace: true });
        }}
      />
    );
  },
  errorComponent: function SessionError() {
    const router = useRouter();
    return (
      <SessionErrorPage
        onRetry={() => {
          void router.invalidate();
        }}
      />
    );
  },
});

const homeRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/",
  component: function HomeRoute() {
    const { api } = homeRoute.useRouteContext();
    return <HomePage api={api} />;
  },
});

/** Страница настроек со всеми пунктами; открытая панель — в search-параметрах адреса. */
const settingsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings",
  validateSearch: SettingsSearchSchema,
  component: function SettingsRoute() {
    const { api } = settingsRoute.useRouteContext();
    const { panel } = settingsRoute.useSearch();
    const navigate = settingsRoute.useNavigate();
    return (
      <SettingsPage
        api={api}
        panel={panel}
        onPanelChange={(next) => {
          void navigate({ search: next === undefined ? {} : { panel: next }, replace: true });
        }}
      />
    );
  },
});

/** Прежний адрес экрана [panel], ставшего панелью: перенаправляет на настройки с открытой панелью. */
function settingsPanelRedirect(panel: SettingsPanel) {
  return () => {
    throw redirect({ to: "/settings", search: { panel }, replace: true });
  };
}

/** Профиль текущего пользователя — теперь панель настроек. */
const editProfileRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/edit-profile",
  beforeLoad: settingsPanelRedirect("edit-profile"),
});

/** Пароль и активные сеансы текущего пользователя — панель настроек «Безопасность». */
const securityRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/security",
  beforeLoad: settingsPanelRedirect("security"),
});

/** Смена филиала — теперь панель настроек. */
const switchBranchRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/switch-branch",
  beforeLoad: settingsPanelRedirect("switch-branch"),
});

/** Справочник залов — теперь панель настроек. */
const hallsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/halls",
  beforeLoad: settingsPanelRedirect("halls"),
});

/** Виджеты расписания — панель настроек. */
const scheduleWidgetsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/schedule-widgets",
  beforeLoad: settingsPanelRedirect("schedule-widgets"),
});

/** Справочник дисциплин — теперь панель настроек. */
const disciplinesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/disciplines",
  beforeLoad: settingsPanelRedirect("disciplines"),
});

/** Справочник источников клиентов — теперь панель настроек. */
const clientSourcesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/client-sources",
  beforeLoad: settingsPanelRedirect("client-sources"),
});

/** Филиалы организации — теперь панель настроек. */
const branchesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/branches",
  beforeLoad: settingsPanelRedirect("branches"),
});

/** Дополнительные атрибуты клиентов — теперь панель настроек. */
const customFieldsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/client-additional-attributes",
  beforeLoad: settingsPanelRedirect("client-additional-attributes"),
});

/** «Входящие»: беседы клиентов и неразобранные чаты связанных каналов. */
const inboxRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/inbox",
  validateSearch: InboxSearchSchema,
  component: function InboxRoute() {
    const { api } = inboxRoute.useRouteContext();
    const search = inboxRoute.useSearch();
    const navigate = inboxRoute.useNavigate();
    return (
      <InboxPage
        api={api}
        search={search}
        onSearchChange={(next: InboxSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Каналы связи. */
const channelsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/channels",
  component: function ChannelsRoute() {
    const { api } = channelsRoute.useRouteContext();
    return <ChannelsPage api={api} />;
  },
});

/** Основные настройки организации — теперь панель настроек. */
const orgSettingsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/basic",
  beforeLoad: settingsPanelRedirect("basic"),
});

/** Баланс организации и пополнение — теперь панель настроек. */
const orgBalanceRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/org-balance",
  beforeLoad: settingsPanelRedirect("org-balance"),
});

/** Страница возврата с оплаты ЮKassa. */
const paymentCompleteRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/org-balance/complete",
  component: PaymentCompletePage,
});

/** Импорт клиентов из файла — теперь панель настроек. */
const clientImportRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/client-import",
  beforeLoad: settingsPanelRedirect("client-import"),
});

/** Журнал действий. */
const auditLogRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/settings/activity-log",
  component: function AuditLogRoute() {
    const { api } = auditLogRoute.useRouteContext();
    return <AuditLogPage api={api} />;
  },
});

/**
 * Список сотрудников организации; карточка, редактирование и создание сотрудника — панелями
 * поверх списка, открытая панель — в search-параметрах адреса.
 */
const employeesRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/employees",
  validateSearch: EmployeeListSearchSchema,
  component: function EmployeesRoute() {
    const { api } = employeesRoute.useRouteContext();
    const search = employeesRoute.useSearch();
    const navigate = employeesRoute.useNavigate();
    return (
      <EmployeesPage
        api={api}
        search={search}
        onPanelChange={(next) => {
          void navigate({ search: next, replace: true });
        }}
      />
    );
  },
});

/** Расписание: режим, дата и фильтры в search-параметрах адреса. */
const scheduleRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/schedule",
  validateSearch: ScheduleSearchSchema,
  component: function ScheduleRoute() {
    const { api } = scheduleRoute.useRouteContext();
    const search = scheduleRoute.useSearch();
    const navigate = scheduleRoute.useNavigate();
    return (
      <SchedulePage
        api={api}
        search={search}
        onSearchChange={(next: ScheduleSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/**
 * Карточка занятия. Некорректный идентификатор не совпадает с маршрутом
 * и даёт «не найдено» без запроса к API.
 */
const sessionRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/sessions/$sessionId",
  params: {
    parse: ({ sessionId }): { sessionId: SessionId } | false => {
      const parsed = SessionIdSchema.safeParse(sessionId);
      return parsed.success ? { sessionId: parsed.data } : false;
    },
    stringify: ({ sessionId }) => ({ sessionId }),
  },
  component: function SessionRoute() {
    const { api } = sessionRoute.useRouteContext();
    const { sessionId } = sessionRoute.useParams();
    const router = useRouter();
    const canGoBack = useCanGoBack();
    return (
      <SessionDetailPage
        api={api}
        sessionId={sessionId}
        onBack={
          canGoBack
            ? () => {
                router.history.back();
              }
            : undefined
        }
      />
    );
  },
});

/** Список групп: фильтры в search-параметрах адреса. */
const groupsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/groups",
  validateSearch: GroupListSearchSchema,
  component: function GroupsRoute() {
    const { api } = groupsRoute.useRouteContext();
    const search = groupsRoute.useSearch();
    const navigate = groupsRoute.useNavigate();
    return (
      <GroupsPage
        api={api}
        search={search}
        onSearchChange={(next: GroupListSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Карточка группы [groupId]. */
const groupRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/groups/$groupId",
  params: {
    parse: ({ groupId }): { groupId: GroupId } | false => {
      const parsed = GroupIdSchema.safeParse(groupId);
      return parsed.success ? { groupId: parsed.data } : false;
    },
    stringify: ({ groupId }) => ({ groupId }),
  },
  validateSearch: GroupDetailSearchSchema,
  component: function GroupRoute() {
    const { api } = groupRoute.useRouteContext();
    const { groupId } = groupRoute.useParams();
    const { tab } = groupRoute.useSearch();
    const navigate = groupRoute.useNavigate();
    return (
      <GroupDetailPage
        api={api}
        groupId={groupId}
        tab={tab ?? "overview"}
        onTabChange={(next) => {
          void navigate({ search: next === "overview" ? {} : { tab: next } });
        }}
      />
    );
  },
});

/** Список клиентов: фильтры и сортировка в search-параметрах адреса. */
const financeRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/finance",
  validateSearch: FinanceSearchSchema,
  component: function FinanceRoute() {
    const { api } = financeRoute.useRouteContext();
    const search = financeRoute.useSearch();
    const navigate = financeRoute.useNavigate();
    return (
      <FinancePage
        api={api}
        search={search}
        onSearchChange={(next: FinanceSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Страница раздела «Отчёты»; загружается отдельным чанком вместе с библиотекой графиков. */
const ReportsPage = lazyRouteComponent(() => import("@/reports/ReportsPage"), "ReportsPage");

/** Экран отчёта; общий чанк с [ReportsPage]. */
const ReportPage = lazyRouteComponent(() => import("@/reports/ReportPage"), "ReportPage");

/** Раздел «Отчёты»: период, филиал и вид (карточки или таблица) в search-параметрах адреса. */
const reportsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/reports",
  validateSearch: ReportSearchSchema,
  component: function ReportsRoute() {
    const { api } = reportsRoute.useRouteContext();
    const search = reportsRoute.useSearch();
    const navigate = reportsRoute.useNavigate();
    return (
      <ReportsPage
        api={api}
        search={search}
        onSearchChange={(next: ReportSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Экран отчёта [reportId] с теми же фильтрами, что у страницы раздела. */
const reportRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/reports/$reportId",
  validateSearch: ReportSearchSchema,
  component: function ReportRoute() {
    const { api } = reportRoute.useRouteContext();
    const { reportId } = reportRoute.useParams();
    const search = reportRoute.useSearch();
    const navigate = reportRoute.useNavigate();
    return (
      <ReportPage
        api={api}
        reportId={reportId}
        search={search}
        onSearchChange={(next: ReportSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Раздел «Справка»; `react-markdown` попадает только в чанк статьи. */
const HelpPage = lazyRouteComponent(() => import("@/help/HelpPage"), "HelpPage");

/** Статья справки; открывается по прямой ссылке. */
const HelpArticlePage = lazyRouteComponent(
  () => import("@/help/HelpArticlePage"),
  "HelpArticlePage",
);

/** Оглавление справки. */
const helpRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/help",
  component: function HelpRoute() {
    const { api } = helpRoute.useRouteContext();
    return <HelpPage api={api} />;
  },
});

/** Статья справки [articleId]. */
const helpArticleRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/help/$articleId",
  component: function HelpArticleRoute() {
    const { api } = helpArticleRoute.useRouteContext();
    const { articleId } = helpArticleRoute.useParams();
    return <HelpArticlePage api={api} articleId={articleId} />;
  },
});

const clientsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/clients",
  validateSearch: ClientListSearchSchema,
  component: function ClientsRoute() {
    const { api } = clientsRoute.useRouteContext();
    const search = clientsRoute.useSearch();
    const navigate = clientsRoute.useNavigate();
    return (
      <ClientsPage
        api={api}
        search={search}
        onSearchChange={(next: ClientListSearch) => {
          void navigate({ search: next });
        }}
      />
    );
  },
});

/** Создание нового клиента. */
const clientNewRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/clients/new",
  component: function ClientNewRoute() {
    const { api } = clientNewRoute.useRouteContext();
    return <ClientCreatePage api={api} />;
  },
});

/**
 * Карточка клиента. Некорректный идентификатор не совпадает с маршрутом
 * и даёт «не найдено» без запроса к API.
 */
const clientRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/clients/$clientId",
  validateSearch: z.object({ membership: MembershipIdSchema.optional().catch(undefined) }),
  params: {
    parse: ({ clientId }): { clientId: ClientId } | false => {
      const parsed = ClientIdSchema.safeParse(clientId);
      return parsed.success ? { clientId: parsed.data } : false;
    },
    stringify: ({ clientId }) => ({ clientId }),
  },
  component: function ClientRoute() {
    const { api } = clientRoute.useRouteContext();
    const { clientId } = clientRoute.useParams();
    const { membership } = clientRoute.useSearch();
    const navigate = clientRoute.useNavigate();
    return (
      <ClientDetailPage
        api={api}
        clientId={clientId}
        linkedMembershipId={membership}
        onCloseLinkedMembership={() => {
          void navigate({ search: {}, replace: true });
        }}
      />
    );
  },
});

/** Редактирование клиента [clientId]. */
const clientEditRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/clients/$clientId/edit",
  params: {
    parse: ({ clientId }): { clientId: ClientId } | false => {
      const parsed = ClientIdSchema.safeParse(clientId);
      return parsed.success ? { clientId: parsed.data } : false;
    },
    stringify: ({ clientId }) => ({ clientId }),
  },
  component: function ClientEditRoute() {
    const { api } = clientEditRoute.useRouteContext();
    const { clientId } = clientEditRoute.useParams();
    return <ClientEditPage api={api} clientId={clientId} />;
  },
});

/** История посещений клиента [clientId] (заглушка, как и в KMP-клиенте). */
const clientVisitHistoryRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/clients/$clientId/visits",
  params: {
    parse: ({ clientId }): { clientId: ClientId } | false => {
      const parsed = ClientIdSchema.safeParse(clientId);
      return parsed.success ? { clientId: parsed.data } : false;
    },
    stringify: ({ clientId }) => ({ clientId }),
  },
  beforeLoad: ({ params }) => {
    throw redirect({ to: "/clients/$clientId", params });
  },
});

/**
 * Список задач: фильтры, сортировка и открытая панель (создание или карточка задачи)
 * в search-параметрах адреса.
 */
const tasksRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/tasks",
  validateSearch: TaskListSearchSchema,
  component: function TasksRoute() {
    const { api } = tasksRoute.useRouteContext();
    const search = tasksRoute.useSearch();
    const navigate = tasksRoute.useNavigate();
    return (
      <TasksPage
        api={api}
        search={search}
        onSearchChange={(next: TaskListSearch) => {
          void navigate({ search: next });
        }}
        onPanelChange={(next: TaskListSearch) => {
          void navigate({ search: next, replace: true });
        }}
      />
    );
  },
});

/** Общая проверка доступа перед показом любого экрана раздела бизнес-процессов. */
const businessProcessesAccessRoute = createRoute({
  getParentRoute: () => appRoute,
  id: "businessProcessesAccess",
  component: function BusinessProcessesAccess() {
    const { api } = businessProcessesAccessRoute.useRouteContext();
    const { t } = useI18n();
    const session = useSession(api);
    return hasPermission(session, "CAN_MANAGE_BUSINESS_PROCESSES") ? (
      <Outlet />
    ) : (
      <section>
        <PageHeader title={t("businessProcesses.title")} />
        <p>{t("businessProcesses.noAccess")}</p>
      </section>
    );
  },
});

const businessProcessesRoute = createRoute({
  getParentRoute: () => businessProcessesAccessRoute,
  path: "/business-processes",
  component: function BusinessProcessesRoute() {
    const { api } = businessProcessesRoute.useRouteContext();
    return <BusinessProcessesPage api={api} />;
  },
});

const businessProcessDraftRoute = createRoute({
  getParentRoute: () => businessProcessesAccessRoute,
  path: "/business-processes/$processId",
  component: function BusinessProcessDraftRoute() {
    const { api } = businessProcessDraftRoute.useRouteContext();
    const { processId } = businessProcessDraftRoute.useParams();
    return <BusinessProcessDraftPage api={api} processId={processId} />;
  },
});

const businessProcessRunHistoryRoute = createRoute({
  getParentRoute: () => businessProcessesAccessRoute,
  path: "/business-processes/runs",
  validateSearch: z.object({ page: z.int32().min(0).optional().catch(undefined) }),
  component: function BusinessProcessRunHistoryRoute() {
    const { api } = businessProcessRunHistoryRoute.useRouteContext();
    const { page = 0 } = businessProcessRunHistoryRoute.useSearch();
    const navigate = businessProcessRunHistoryRoute.useNavigate();
    return (
      <BusinessProcessRunHistoryPage
        api={api}
        page={page}
        onPageChange={(next) => {
          void navigate({ search: next === 0 ? {} : { page: next } });
        }}
      />
    );
  },
});

const businessProcessRunRoute = createRoute({
  getParentRoute: () => businessProcessesAccessRoute,
  path: "/business-processes/runs/$runId",
  validateSearch: z.object({ stepId: BusinessProcessStepIdSchema.optional().catch(undefined) }),
  params: {
    parse: ({ runId }): { runId: BusinessProcessRunId } | false => {
      const parsed = BusinessProcessRunIdSchema.safeParse(runId);
      return parsed.success ? { runId: parsed.data } : false;
    },
    stringify: ({ runId }) => ({ runId }),
  },
  component: function BusinessProcessRunRoute() {
    const { api } = businessProcessRunRoute.useRouteContext();
    const { runId } = businessProcessRunRoute.useParams();
    const { stepId } = businessProcessRunRoute.useSearch();
    return <BusinessProcessRunPage api={api} runId={runId} stepId={stepId} />;
  },
});

const notificationRoute = createRoute({
  getParentRoute: () => appRoute,
  path: "/notifications/$notificationId",
  params: {
    parse: ({ notificationId }): { notificationId: NotificationId } | false => {
      const parsed = NotificationIdSchema.safeParse(notificationId);
      return parsed.success ? { notificationId: parsed.data } : false;
    },
    stringify: ({ notificationId }) => ({ notificationId }),
  },
  component: function NotificationRoute() {
    const { api } = notificationRoute.useRouteContext();
    const { notificationId } = notificationRoute.useParams();
    const router = useRouter();
    const canGoBack = useCanGoBack();
    return (
      <NotificationDetailPage
        api={api}
        notificationId={notificationId}
        onBack={
          canGoBack
            ? () => {
                router.history.back();
              }
            : undefined
        }
      />
    );
  },
});

const routeTree = rootRoute.addChildren([
  widgetRoute,
  loginRoute,
  signUpRoute,
  confirmEmailRoute,
  forgotPasswordRoute,
  resetPasswordRoute,
  appRoute.addChildren([
    homeRoute,
    settingsRoute,
    editProfileRoute,
    securityRoute,
    switchBranchRoute,
    hallsRoute,
    scheduleWidgetsRoute,
    disciplinesRoute,
    clientSourcesRoute,
    branchesRoute,
    customFieldsRoute,
    channelsRoute,
    inboxRoute,
    orgSettingsRoute,
    orgBalanceRoute,
    paymentCompleteRoute,
    clientImportRoute,
    auditLogRoute,
    scheduleRoute,
    sessionRoute,
    groupsRoute,
    groupRoute,
    employeesRoute,
    clientsRoute,
    financeRoute,
    reportsRoute,
    reportRoute,
    helpRoute,
    helpArticleRoute,
    clientNewRoute,
    clientRoute,
    clientEditRoute,
    clientVisitHistoryRoute,
    tasksRoute,
    notificationRoute,
    businessProcessesAccessRoute.addChildren([
      businessProcessesRoute,
      businessProcessDraftRoute,
      businessProcessRunHistoryRoute,
      businessProcessRunRoute,
    ]),
  ]),
]);

/** Роутер приложения с зависимостями [context] и историей [history]. */
function createAppRouter(context: RouterContext, history: RouterHistory | undefined) {
  return createRouter({
    routeTree,
    context,
    basepath: BASE_PATH === "" ? "/" : BASE_PATH,
    defaultPreload: "intent",
    ...(history === undefined ? {} : { history }),
  });
}

/**
 * Роутер приложения. Его тип содержит `any` из объявлений TanStack Router (родитель корневого
 * маршрута), поэтому тип роутера не выходит за этот файл: наружу отдаются только
 * [createAppRouting], [StaticAppPath] и [isStaticAppPath].
 */
type AppRouter = ReturnType<typeof createAppRouter>;

declare module "@tanstack/react-router" {
  interface Register {
    router: AppRouter;
  }
}

/** Путь маршрута веб-клиента без параметров — на него можно сослаться типизированной ссылкой. */
export type StaticAppPath = Exclude<keyof AppRouter["routesByPath"], `${string}$${string}`>;

/** Все пути без параметров; `Record` не даёт забыть новый маршрут или оставить удалённый. */
const staticAppPaths: Readonly<Record<StaticAppPath, true>> = {
  "/": true,
  "/login": true,
  "/sign-up": true,
  "/confirm-email": true,
  "/forgot-password": true,
  "/reset-password": true,
  "/settings": true,
  "/settings/edit-profile": true,
  "/settings/security": true,
  "/settings/switch-branch": true,
  "/settings/halls": true,
  "/settings/schedule-widgets": true,
  "/settings/disciplines": true,
  "/settings/client-sources": true,
  "/settings/branches": true,
  "/settings/client-additional-attributes": true,
  "/settings/channels": true,
  "/inbox": true,
  "/settings/basic": true,
  "/settings/org-balance": true,
  "/settings/org-balance/complete": true,
  "/settings/client-import": true,
  "/settings/activity-log": true,
  "/schedule": true,
  "/groups": true,
  "/employees": true,
  "/clients": true,
  "/finance": true,
  "/reports": true,
  "/help": true,
  "/clients/new": true,
  "/tasks": true,
  "/business-processes": true,
  "/business-processes/runs": true,
};

/** Истина, если [path] — маршрут веб-клиента без параметров. */
export function isStaticAppPath(path: string): path is StaticAppPath {
  return Object.hasOwn(staticAppPaths, path);
}

/**
 * Публичные страницы авторизации: потеря сессии на них не уводит на вход,
 * в том числе при предварительной загрузке ссылки на страницу входа.
 */
const publicAuthPaths: ReadonlySet<string> = new Set<StaticAppPath>([
  "/login",
  "/sign-up",
  "/forgot-password",
  "/reset-password",
  "/confirm-email",
]);

/** Маршрутизация приложения: элемент для рендера и переход на вход при потере сессии. */
export interface AppRouting {
  /** `RouterProvider` с роутером приложения. */
  readonly element: ReactElement;
  /**
   * Открывает вход с адресом возврата на текущую страницу. На публичных страницах авторизации
   * ничего не делает: пользователь остаётся на своей странице, адрес возврата не затирается.
   */
  readonly redirectToLogin: () => void;
}

/** Маршрутизация приложения с зависимостями [context]; [history] подменяется в тестах. */
export function createAppRouting(context: RouterContext, history?: RouterHistory): AppRouting {
  const router = createAppRouter(context, history);
  return {
    element: <RouterProvider router={router} />,
    redirectToLogin: () => {
      const { pathname, href } = router.latestLocation;
      if (!publicAuthPaths.has(pathname)) {
        void router.navigate({ to: "/login", search: { redirect: href }, replace: true });
      }
    },
  };
}
