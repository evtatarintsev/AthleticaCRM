package org.athletica.crm

import io.ktor.client.engine.cio.CIO
import io.ktor.server.application.Application
import io.ktor.server.application.log
import io.ktor.server.config.ApplicationConfig
import io.minio.MinioClient
import io.r2dbc.pool.ConnectionPool
import io.r2dbc.pool.ConnectionPoolConfiguration
import io.r2dbc.spi.ConnectionFactories
import io.r2dbc.spi.ConnectionFactoryOptions
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import org.athletica.crm.assistant.AssistantService
import org.athletica.crm.assistant.imports.ImportDrafts
import org.athletica.crm.assistant.imports.PhotoRecognizer
import org.athletica.crm.assistant.provider.AssistantConnection
import org.athletica.crm.assistant.storage.AssistantStorage
import org.athletica.crm.assistant.tools.ClientDrafts
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.time.TestClock
import org.athletica.crm.demo.DemoAuth
import org.athletica.crm.demo.DemoData
import org.athletica.crm.domain.attendance.AttendanceLabels
import org.athletica.crm.domain.attendance.AuditAttendanceLabels
import org.athletica.crm.domain.attendance.DbAttendanceLabels
import org.athletica.crm.domain.attendance.DbParticipations
import org.athletica.crm.domain.attendance.DbSessionJournals
import org.athletica.crm.domain.attendance.Participations
import org.athletica.crm.domain.attendance.SessionJournals
import org.athletica.crm.domain.attendancecontrol.AttendanceControls
import org.athletica.crm.domain.attendancecontrol.DbAttendanceControls
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.auth.AuditAuth
import org.athletica.crm.domain.auth.Auth
import org.athletica.crm.domain.auth.AuthSessions
import org.athletica.crm.domain.auth.DbAuth
import org.athletica.crm.domain.auth.DbAuthSessions
import org.athletica.crm.domain.auth.DbUsers
import org.athletica.crm.domain.auth.EmailVerificationConfig
import org.athletica.crm.domain.auth.EmailVerifications
import org.athletica.crm.domain.auth.PasswordResets
import org.athletica.crm.domain.branch.AuditBranches
import org.athletica.crm.domain.branch.Branches
import org.athletica.crm.domain.branch.DbBranches
import org.athletica.crm.domain.cashaccounts.CashAccounts
import org.athletica.crm.domain.casharticles.CashArticles
import org.athletica.crm.domain.channels.AuditChannelIntegrations
import org.athletica.crm.domain.channels.ChannelBindings
import org.athletica.crm.domain.channels.ChannelChats
import org.athletica.crm.domain.channels.ChannelConfigVerifier
import org.athletica.crm.domain.channels.ChannelIntegrations
import org.athletica.crm.domain.channels.ChannelTransports
import org.athletica.crm.domain.channels.DbChannelBindings
import org.athletica.crm.domain.channels.DbChannelChats
import org.athletica.crm.domain.channels.DbChannelIntegrations
import org.athletica.crm.domain.clientapp.AuditClientAppSettings
import org.athletica.crm.domain.clientapp.ClientAppAbsenceNotices
import org.athletica.crm.domain.clientapp.ClientAppAccesses
import org.athletica.crm.domain.clientapp.ClientAppConfig
import org.athletica.crm.domain.clientapp.ClientAppSettings
import org.athletica.crm.domain.clientapp.DbClientAppAbsenceNotices
import org.athletica.crm.domain.clientapp.DbClientAppAccesses
import org.athletica.crm.domain.clientapp.DbClientAppSettings
import org.athletica.crm.domain.clientapp.auth.ClientAppAccounts
import org.athletica.crm.domain.clientapp.auth.ClientAppCodes
import org.athletica.crm.domain.clientapp.auth.ClientAppSessions
import org.athletica.crm.domain.clientapp.auth.DbClientAppAccounts
import org.athletica.crm.domain.clientapp.auth.DbClientAppCodes
import org.athletica.crm.domain.clientapp.auth.DbClientAppSessions
import org.athletica.crm.domain.clientapp.codes.CallCheck
import org.athletica.crm.domain.clientapp.codes.LoggingVerificationCodeSender
import org.athletica.crm.domain.clientapp.codes.TelegramVerificationCodeSender
import org.athletica.crm.domain.clientapp.codes.VerificationCodeSender
import org.athletica.crm.domain.clientcard.ClientCardSectionSettings
import org.athletica.crm.domain.clientcard.DbClientCardSectionSettings
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.domain.clientnotes.ClientNotes
import org.athletica.crm.domain.clientnotes.DbClientNotes
import org.athletica.crm.domain.clients.AuditClients
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.clients.DbClients
import org.athletica.crm.domain.conversations.ConversationReadStates
import org.athletica.crm.domain.conversations.DbConversationReadStates
import org.athletica.crm.domain.conversations.DbConversations
import org.athletica.crm.domain.customfields.AuditCustomFieldDefinitions
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.customfields.DbCustomFieldDefinitions
import org.athletica.crm.domain.discipline.AuditDisciplines
import org.athletica.crm.domain.discipline.DbDisciplines
import org.athletica.crm.domain.discipline.Disciplines
import org.athletica.crm.domain.employees.AuditEmployees
import org.athletica.crm.domain.employees.DbEmployees
import org.athletica.crm.domain.employees.DbRoles
import org.athletica.crm.domain.employees.EmailEmployees
import org.athletica.crm.domain.employees.EmployeePresence
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.employees.Roles
import org.athletica.crm.domain.enrollments.AuditEnrollments
import org.athletica.crm.domain.enrollments.DbEnrollments
import org.athletica.crm.domain.enrollments.Enrollments
import org.athletica.crm.domain.events.AttendanceChanged
import org.athletica.crm.domain.events.AttendanceMarked
import org.athletica.crm.domain.events.DomainEventBus
import org.athletica.crm.domain.events.DomainEventWorker
import org.athletica.crm.domain.events.SessionCompleted
import org.athletica.crm.domain.groups.AuditGroups
import org.athletica.crm.domain.groups.DbGroupSchedule
import org.athletica.crm.domain.groups.DbGroups
import org.athletica.crm.domain.groups.GroupSchedule
import org.athletica.crm.domain.groups.Groups
import org.athletica.crm.domain.hall.AuditHalls
import org.athletica.crm.domain.hall.DbHalls
import org.athletica.crm.domain.hall.Halls
import org.athletica.crm.domain.inbound.DbInboundReceipts
import org.athletica.crm.domain.inbound.InboundReceipts
import org.athletica.crm.domain.leadSource.AuditLeadSources
import org.athletica.crm.domain.leadSource.DbLeadSources
import org.athletica.crm.domain.leadSource.LeadSources
import org.athletica.crm.domain.ledger.Ledger
import org.athletica.crm.domain.mail.DbEmailDispatcher
import org.athletica.crm.domain.mail.DbOrgEmails
import org.athletica.crm.domain.mail.EmailDispatcher
import org.athletica.crm.domain.mail.Mailbox
import org.athletica.crm.domain.mail.OrgEmails
import org.athletica.crm.domain.medicalcertificates.DbMedicalCertificateSettings
import org.athletica.crm.domain.medicalcertificates.DbMedicalCertificates
import org.athletica.crm.domain.medicalcertificates.MedicalCertificateSettings
import org.athletica.crm.domain.medicalcertificates.MedicalCertificates
import org.athletica.crm.domain.memberships.AuditMemberships
import org.athletica.crm.domain.memberships.DbMemberships
import org.athletica.crm.domain.memberships.Memberships
import org.athletica.crm.domain.messagedelivery.DbDeliveries
import org.athletica.crm.domain.messagedelivery.MessageDispatcher
import org.athletica.crm.domain.notifications.DbNotifications
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.domain.org.DbOrgCalendar
import org.athletica.crm.domain.org.DbOrganizations
import org.athletica.crm.domain.org.LocMemCachedOrganizations
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.domain.org.Organizations
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.athletica.crm.domain.orgbalance.LocMemCachedOrgBalances
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.domain.payment.DbPayments
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.domain.sales.Sales
import org.athletica.crm.domain.sessions.AuditSessions
import org.athletica.crm.domain.sessions.DbScheduleSync
import org.athletica.crm.domain.sessions.DbSessions
import org.athletica.crm.domain.sessions.ScheduleSync
import org.athletica.crm.domain.sessions.Sessions
import org.athletica.crm.domain.settings.DbUserDisplaySettings
import org.athletica.crm.domain.settings.UserDisplaySettings
import org.athletica.crm.domain.tariffs.AuditTariffPlans
import org.athletica.crm.domain.tariffs.DbTariffPlans
import org.athletica.crm.domain.tariffs.TariffPlans
import org.athletica.crm.domain.tasks.DbTasks
import org.athletica.crm.domain.tasks.Tasks
import org.athletica.crm.domain.telegramgateway.TelegramGateway
import org.athletica.crm.domain.widgets.AuditScheduleWidgets
import org.athletica.crm.domain.widgets.DbScheduleWidgets
import org.athletica.crm.domain.widgets.ScheduleWidgets
import org.athletica.crm.help.HelpArticles
import org.athletica.crm.read.ReadViews
import org.athletica.crm.security.ClientAppJwtConfig
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.security.PasswordHasher
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.usecases.clientapp.ClientAppAccountDeletion
import org.athletica.crm.usecases.clientapp.ClientAppAdmin
import org.athletica.crm.usecases.clientapp.ClientAppConnections
import org.athletica.crm.usecases.clientapp.ClientAppSignIn
import org.athletica.crm.usecases.clientapp.VerificationBilling
import org.athletica.crm.usecases.clientapp.VerificationCodeDelivery
import org.athletica.crm.usecases.clientapp.VerificationPrices
import org.athletica.crm.usecases.finance.CashOperations
import org.athletica.crm.usecases.finance.ClientPayments
import org.athletica.crm.usecases.finance.SaleActions
import org.athletica.crm.usecases.medicalcertificates.MedicalCertificateActions
import org.athletica.crm.usecases.memberships.DebitReconciliation
import org.athletica.crm.usecases.memberships.MembershipScheduler
import org.athletica.crm.usecases.messaging.InboundStores
import org.athletica.crm.usecases.sessions.OverdueJournalScheduler
import org.athletica.infra.mail.SmtpConfig
import org.athletica.infra.mail.SmtpMailbox
import org.athletica.infra.messaging.ProviderChannelConfigVerifier
import org.athletica.infra.messaging.ProviderChannelTransports
import org.athletica.infra.messaging.smsaero.SmsAeroApi
import org.athletica.infra.messaging.smsaero.createSmsAeroHttpClient
import org.athletica.infra.messaging.telegram.TelegramBotApi
import org.athletica.infra.messaging.telegram.TelegramPollState
import org.athletica.infra.messaging.telegram.TelegramPoller
import org.athletica.infra.messaging.telegram.TelegramPollingSupervisor
import org.athletica.infra.messaging.telegram.TelegramProxy
import org.athletica.infra.messaging.telegram.createTelegramHttpClients
import org.athletica.infra.smsru.SmsRuApi
import org.athletica.infra.smsru.SmsRuCallCheck
import org.athletica.infra.smsru.createSmsRuHttpClient
import org.athletica.infra.telegram.gateway.ProviderTelegramGateway
import org.athletica.infra.telegram.gateway.TelegramGatewayApi
import org.athletica.infra.yookassa.YookassaApi
import org.athletica.infra.yookassa.YookassaConfig
import org.athletica.infra.yookassa.YookassaPaymentGateway
import org.athletica.infra.yookassa.createYookassaHttpClient
import java.math.BigDecimal
import kotlin.time.Clock
import kotlin.time.Duration.Companion.seconds
import kotlin.uuid.Uuid

data class Di(
    val databaseConfig: DatabaseConfig,
    val database: Database,
    val mailbox: Mailbox,
    val minio: MinioService,
    val passwordHasher: PasswordHasher,
    val audit: AuditLog,
    val jwtConfig: JwtConfig,
    val orgEmails: OrgEmails,
    /**
     * Бизнес-часы: всё «сейчас» и «сегодня» продукта (на стенде e2e с хуками — `TestClock`).
     * Сроки токенов и сессий идут по системному времени (`JwtConfig.now()`).
     */
    val clock: Clock = Clock.System,
    val emailDispatcher: EmailDispatcher,
    val orgBalances: OrgBalances,
    val organizations: Organizations,
    val clients: Clients,
    val clientNotes: ClientNotes = DbClientNotes(clock),
    val branches: Branches,
    val customFieldDefinitions: CustomFieldDefinitions,
    val userDisplaySettings: UserDisplaySettings = DbUserDisplaySettings(),
    val tasks: Tasks = DbTasks(clock),
    val notifications: Notifications = DbNotifications(clock),
    val yookassaConfig: YookassaConfig,
    val payments: Payments,
    val paymentGateway: PaymentGateway,
    val assistantConnection: AssistantConnection = AssistantConnection.unavailable(),
    val photoRecognizer: PhotoRecognizer = PhotoRecognizer.unavailable(),
    val telegramApi: TelegramBotApi = TelegramBotApi(createTelegramHttpClients(emptyList())),
    val smsAeroApi: SmsAeroApi = SmsAeroApi(createSmsAeroHttpClient()),
    val telegramGatewayApi: TelegramGatewayApi = TelegramGatewayApi(createTelegramHttpClients(emptyList())),
    val roles: Roles = DbRoles(),
    val emailVerificationConfig: EmailVerificationConfig = EmailVerificationConfig("http://localhost:5173"),
    val authSessions: AuthSessions = DbAuthSessions(),
    val employees: Employees =
        AuditEmployees(
            EmailEmployees(DbEmployees(DbUsers(passwordHasher), roles, clock, authSessions), orgEmails),
            audit,
        ),
    /** Наполнитель демо-режима; `null` — демо-режим выключен и регистрация не наполняет организацию. */
    val demoData: DemoData? = null,
    /** Токен Telegram Gateway платформы для кодов входа в кабинет; пусто — коды в Telegram не отправляются. */
    val telegramGatewayToken: String = "",
    /** Отправитель кодов входа в кабинет; `null` — Telegram Gateway платформы. */
    val verificationCodeSender: VerificationCodeSender? = null,
    /** Проверка входа звонком. */
    val callCheck: CallCheck,
    /** Цены подтверждения входа и порог долга. */
    val verificationPrices: VerificationPrices = VerificationPrices(Money.zero(Currency.RUB), Money.zero(Currency.RUB), Money(50_000, Currency.RUB)),
    /** Ставить ли cookie с токенами CRM и кабинета с `Secure`: выключается только в режиме разработки по HTTP. */
    val secureCookies: Boolean = false,
    /** Настройки кабинета клиента. */
    val clientAppConfig: ClientAppConfig = ClientAppConfig("http://localhost:5174", "dev", secureCookies),
    /** Токены кабинета клиента. */
    val clientAppJwtConfig: ClientAppJwtConfig = ClientAppJwtConfig("dev-jwt-secret", accessTokenTtlMinutes = 15, refreshTokenTtlDays = 60),
    /** Токен тестовых хуков стенда e2e (маршруты `/api/test/…`); пусто — маршрутов нет. */
    val testHooksToken: String = "",
) {
    /** Фоновые задачи вне запроса (доставка кодов кабинета); отменяется при остановке приложения. */
    val backgroundScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    val employeePresence = EmployeePresence()
    val emailVerifications = EmailVerifications(orgEmails, notifications, audit, emailVerificationConfig)
    val passwordResets = PasswordResets(orgEmails, authSessions, emailVerifications, audit, passwordHasher, emailVerificationConfig)
    val auth: Auth =
        AuditAuth(DbAuth(passwordHasher, employees, organizations, branches, userDisplaySettings, emailVerifications, authSessions), audit).let { auth ->
            demoData?.let { DemoAuth(auth, it, employees, DbOrgCalendar(clock)) } ?: auth
        }
    val disciplines: Disciplines = AuditDisciplines(DbDisciplines(), audit)
    val tariffPlans: TariffPlans = AuditTariffPlans(DbTariffPlans(), audit)
    val memberships: Memberships = AuditMemberships(DbMemberships(clock), audit)
    val orgCalendar: OrgCalendar = DbOrgCalendar(clock)
    val ledger: Ledger = Ledger(orgCalendar, clock)
    val cashAccounts: CashAccounts = CashAccounts(ledger, orgCalendar)
    val cashArticles: CashArticles = CashArticles()
    val sales: Sales = Sales(ledger, orgCalendar)
    val clientPayments: ClientPayments = ClientPayments(ledger, cashAccounts, cashArticles, sales, calendar = orgCalendar, audit = audit)
    val saleActions: SaleActions = SaleActions(memberships, ledger, sales, clientPayments, cashAccounts, orgCalendar)
    val cashOperations: CashOperations = CashOperations(ledger, cashAccounts, cashArticles)
    val leadSources: LeadSources = AuditLeadSources(DbLeadSources(), audit)
    val bus: DomainEventBus = DomainEventBus()
    val scheduleSync: ScheduleSync = DbScheduleSync(orgCalendar)
    val groups: Groups = AuditGroups(DbGroups(scheduleSync), audit)
    val enrollments: Enrollments = AuditEnrollments(DbEnrollments(clock), audit)
    val sessions: Sessions = AuditSessions(DbSessions(bus, clock), audit)
    val attendanceLabels: AttendanceLabels = AuditAttendanceLabels(DbAttendanceLabels(clock), audit)
    val sessionJournals: SessionJournals = DbSessionJournals(attendanceLabels, bus, clock)
    val groupSchedule: GroupSchedule = DbGroupSchedule(orgCalendar, scheduleSync)
    val halls: Halls = AuditHalls(DbHalls(), audit)
    val scheduleWidgets: ScheduleWidgets = AuditScheduleWidgets(DbScheduleWidgets(), audit)
    val eventWorker: DomainEventWorker = DomainEventWorker(database, bus)
    val clientContacts = DbClientContacts(clock)
    val assistantStorage = AssistantStorage(orgCalendar, clock)
    val importDrafts = ImportDrafts(assistantStorage, clients, clientContacts, customFieldDefinitions)
    val helpArticles = HelpArticles()
    val assistant =
        AssistantService(
            database,
            assistantConnection,
            assistantStorage,
            ClientDrafts(assistantStorage, clients, clientContacts, customFieldDefinitions),
            employees,
            customFieldDefinitions,
            importDrafts,
            photoRecognizer,
            minio,
            helpArticles,
        )
    val views = ReadViews()
    val participations: Participations = DbParticipations()
    val debitReconciliation: DebitReconciliation =
        DebitReconciliation(database, memberships, participations, notifications, employees, orgCalendar, views.unpaidSessions, tasks, clock)
    val membershipScheduler: MembershipScheduler =
        MembershipScheduler(database, memberships, notifications, employees, orgCalendar, views.unpaidSessions, tasks, clock)
    val clientCardSections: ClientCardSectionSettings = DbClientCardSectionSettings()
    val attendanceControls: AttendanceControls = DbAttendanceControls()
    val medicalCertificateSettings: MedicalCertificateSettings = DbMedicalCertificateSettings()
    val medicalCertificates: MedicalCertificates = DbMedicalCertificates()
    val medicalCertificateActions =
        MedicalCertificateActions(database, medicalCertificateSettings, medicalCertificates, clients, tasks, minio, audit, clock)
    val overdueJournalScheduler: OverdueJournalScheduler = OverdueJournalScheduler(database, tasks, clock)
    val channelBindings: ChannelBindings = DbChannelBindings()
    val inboundReceipts: InboundReceipts = DbInboundReceipts(clock)
    val channelTransports: ChannelTransports = ProviderChannelTransports(telegramApi, smsAeroApi)
    val channelConfigVerifier: ChannelConfigVerifier = ProviderChannelConfigVerifier(telegramApi, smsAeroApi)
    val channelIntegrations: ChannelIntegrations =
        AuditChannelIntegrations(DbChannelIntegrations(channelTransports, clientContacts, channelBindings), audit)
    val telegramGateway: TelegramGateway = ProviderTelegramGateway(telegramGatewayApi, telegramGatewayToken)
    val conversations = DbConversations(clock)
    val conversationReadStates: ConversationReadStates = DbConversationReadStates()
    val channelChats: ChannelChats = DbChannelChats()
    val inboundStores = InboundStores(channelBindings, inboundReceipts, conversations, channelChats, clientContacts)
    val deliveries = DbDeliveries(clock)
    val clientAppAccesses: ClientAppAccesses = DbClientAppAccesses(clock)
    val clientAppAbsenceNotices: ClientAppAbsenceNotices = DbClientAppAbsenceNotices()
    val clientAppSessions: ClientAppSessions = DbClientAppSessions()
    val clientAppCodes: ClientAppCodes = DbClientAppCodes()
    val clientAppAccounts: ClientAppAccounts = DbClientAppAccounts()
    val verificationBilling = VerificationBilling(orgBalances, notifications, verificationPrices)
    val clientAppSignIn =
        ClientAppSignIn(
            database,
            clientAppCodes,
            clientAppAccounts,
            clientAppSessions,
            callCheck,
            verificationBilling,
            clientAppConfig.termsVersion,
            clientAppJwtConfig.refreshTokenTtl,
        )
    val clientAppAccountDeletion = ClientAppAccountDeletion(database, clientAppAccounts, clientAppSessions, clientAppAccesses)
    val clientAppConnections = ClientAppConnections(database, clientAppAccounts, clientAppAccesses, tasks)
    val clientAppSettings: ClientAppSettings = AuditClientAppSettings(DbClientAppSettings(), audit)
    val clientAppAdmin =
        ClientAppAdmin(
            clientAppSettings,
            clientAppAccesses,
            verificationBilling,
            channelIntegrations,
            conversations,
            deliveries,
            organizations,
            clientAppConfig,
            audit,
        )
    val verificationCodeDelivery =
        VerificationCodeDelivery(database, clientAppCodes, verificationBilling, verificationCodeSender ?: TelegramVerificationCodeSender(telegramGateway))
    val messageDispatcher: MessageDispatcher =
        MessageDispatcher(database, deliveries, channelIntegrations)
    val telegramPollState = TelegramPollState(leaseFor = 60.seconds)
    val telegramPolling: TelegramPollingSupervisor =
        Uuid.random().toString().let { instanceId ->
            TelegramPollingSupervisor(
                db = database,
                factory = { integration ->
                    TelegramPoller(integration, telegramApi, database, telegramPollState, inboundStores, instanceId)
                },
            )
        }

    init {
        bus.on<SessionCompleted> { orgId, event -> debitReconciliation.sessionCompleted(orgId, event) }
        bus.on<AttendanceChanged> { orgId, event -> debitReconciliation.attendanceChanged(orgId, event) }
        bus.on<AttendanceMarked> { orgId, event -> debitReconciliation.attendanceMarked(orgId, event) }
    }
}

data class DatabaseConfig(
    val url: String,
    val user: String,
    val password: String,
)

fun Application.di(): Di {
    checkSecrets(environment.config, developmentMode)
    val dbConfig = databaseConfig()
    val db = createDatabase(dbConfig)
    val mb = mailbox()
    val passwordHasher = PasswordHasher()
    val ykConfig = yookassaConfig()
    val orgEmails = DbOrgEmails()
    val audit = PostgresAuditLog()
    val telegramClients = createTelegramHttpClients(telegramProxies())
    val testHooksToken = environment.config.property("testHooks.token").getString()
    val clock: Clock = if (testHooksToken.isBlank()) Clock.System else TestClock()
    val config = environment.config
    return Di(
        dbConfig,
        db,
        mb,
        minio(),
        passwordHasher,
        audit,
        jwtConfig(),
        orgEmails,
        clock = clock,
        emailDispatcher = DbEmailDispatcher(db, orgEmails, mb, checkEvery = 10.seconds),
        orgBalances = LocMemCachedOrgBalances(DbOrgBalances()),
        organizations = LocMemCachedOrganizations(DbOrganizations()),
        clients = AuditClients(DbClients(), audit),
        branches = AuditBranches(DbBranches(), audit),
        customFieldDefinitions = AuditCustomFieldDefinitions(DbCustomFieldDefinitions(), audit),
        userDisplaySettings = DbUserDisplaySettings(),
        yookassaConfig = ykConfig,
        payments = DbPayments(clock),
        paymentGateway = YookassaPaymentGateway(YookassaApi(createYookassaHttpClient(CIO), ykConfig)),
        telegramApi = TelegramBotApi(telegramClients, config.property("telegram.apiUrl").getString()),
        smsAeroApi = SmsAeroApi(createSmsAeroHttpClient(), config.property("smsAero.apiUrl").getString()),
        telegramGatewayApi = TelegramGatewayApi(telegramClients, config.property("telegramGateway.apiUrl").getString()),
        assistantConnection = AssistantConnection.from(environment.config),
        photoRecognizer = PhotoRecognizer.from(environment.config),
        emailVerificationConfig = EmailVerificationConfig(environment.config.property("emailVerification.publicUrl").getString()),
        demoData = if (environment.config.property("demo.enabled").getString().toBoolean()) DemoData(clock, audit = audit) else null,
        telegramGatewayToken = environment.config.property("telegramGateway.token").getString(),
        verificationCodeSender = if (developmentMode) LoggingVerificationCodeSender() else null,
        callCheck =
            config.property("smsRu.apiId").getString().let { apiId ->
                check(developmentMode || apiId.isNotBlank()) { "SMSRU_API_ID не задан: вход звонком в кабинет не будет работать" }
                SmsRuCallCheck(SmsRuApi(createSmsRuHttpClient(), apiId, config.property("smsRu.apiUrl").getString()))
            },
        verificationPrices = verificationPrices(),
        clientAppConfig =
            ClientAppConfig(
                publicUrl = environment.config.property("clientApp.publicUrl").getString(),
                termsVersion = environment.config.property("clientApp.termsVersion").getString(),
                secureCookies = !developmentMode,
            ),
        secureCookies = !developmentMode,
        clientAppJwtConfig =
            ClientAppJwtConfig(
                secret = environment.config.property("jwt.secret").getString(),
                accessTokenTtlMinutes = environment.config.property("clientApp.accessTokenTtlMinutes").getString().toLong(),
                refreshTokenTtlDays = environment.config.property("clientApp.refreshTokenTtlDays").getString().toLong(),
            ),
        testHooksToken = testHooksToken,
    )
}

/**
 * Останавливает запуск вне режима разработки ([developmentMode]), если секреты [config] пусты, коротки или
 * остались значениями по умолчанию из `application.conf`. Сообщение называет переменную, но не значение.
 */
fun checkSecrets(config: ApplicationConfig, developmentMode: Boolean) {
    val jwtSecret = config.property("jwt.secret").getString()
    check(developmentMode || (jwtSecret.toByteArray().size >= 32 && jwtSecret != "dev-jwt-secret")) {
        "JWT_SECRET не задан или короче 32 байт"
    }
    check(developmentMode || config.property("storage.accessKey").getString() != "storage_access_key") {
        "STORAGE_ACCESS_KEY не задан: ключ хранилища по умолчанию"
    }
    check(developmentMode || config.property("storage.secretKey").getString() != "storage_secret_key") {
        "STORAGE_SECRET_KEY не задан: ключ хранилища по умолчанию"
    }
    val yookassaKey = config.property("yookassa.secretKey").getString()
    check(developmentMode || (yookassaKey.isNotBlank() && yookassaKey != "test_secret_key")) {
        "YOOKASSA_SECRET_KEY не задан"
    }
}

/**
 * Прокси для запросов к Telegram Bot API из `telegram.proxies` (env `TELEGRAM_PROXIES`):
 * URL через запятую, пустая строка — прямой доступ. Некорректная запись останавливает запуск.
 */
fun Application.telegramProxies(): List<TelegramProxy> =
    TelegramProxy
        .parseList(environment.config.property("telegram.proxies").getString())

/**
 * Цены подтверждения входа в кабинет и порог долга из `clientApp.verification` (рубли, например `1.50`).
 * Порог не больше нуля или неверная сумма останавливают запуск.
 */
fun Application.verificationPrices(): VerificationPrices {
    fun rub(path: String): Money = Money(BigDecimal(environment.config.property("clientApp.verification.$path").getString().trim()).movePointRight(Currency.RUB.fractionDigits).longValueExact(), Currency.RUB)
    return VerificationPrices(
        telegram = rub("telegram.cost") + rub("telegram.markup"),
        call = rub("call.cost") + rub("call.markup"),
        debtThreshold = rub("debtThreshold"),
    )
}

/** Создаёт [YookassaConfig] из конфигурации приложения. */
fun Application.yookassaConfig() =
    YookassaConfig(
        shopId = environment.config.property("yookassa.shopId").getString(),
        secretKey = environment.config.property("yookassa.secretKey").getString(),
        testMode = environment.config.property("yookassa.testMode").getString().toBoolean(),
        returnUrl = environment.config.property("yookassa.returnUrl").getString(),
        endpointUrl = environment.config.property("yookassa.apiUrl").getString(),
    )

fun Application.databaseConfig() =
    DatabaseConfig(
        environment.config.property("database.url").getString(),
        environment.config.property("database.user").getString(),
        environment.config.property("database.password").getString(),
    )

/**
 * Создаёт [Mailbox] на основе SMTP-настроек из конфигурации.
 */
fun Application.mailbox(): Mailbox =
    SmtpMailbox(
        SmtpConfig(
            host = environment.config.property("smtp.host").getString(),
            port = environment.config.property("smtp.port").getString().toInt(),
            username = environment.config.property("smtp.username").getString(),
            password = environment.config.property("smtp.password").getString(),
            fromAddress = environment.config.property("smtp.fromAddress").getString(),
            fromName = environment.config.property("smtp.fromName").getString(),
        ),
    )

fun Application.minio(): MinioService {
    val accessKey = environment.config.property("storage.accessKey").getString()
    val secretKey = environment.config.property("storage.secretKey").getString()
    val bucket = environment.config.property("storage.bucket").getString()
    val region = environment.config.property("storage.region").getString()
    return MinioService(
        internalClient =
            MinioClient
                .builder()
                .endpoint(environment.config.property("storage.endpoint").getString())
                .credentials(accessKey, secretKey)
                .region(region)
                .build(),
        publicClient =
            MinioClient
                .builder()
                .endpoint(environment.config.property("storage.publicEndpoint").getString())
                .credentials(accessKey, secretKey)
                .region(region)
                .build(),
        bucket = bucket,
    ).also {
        log.info("Подключение к MinIO ${environment.config.property("storage.endpoint").getString()}, бакет $bucket...")
        it.ensureBucketExists()
        log.info("MinIO доступен")
    }
}

/**
 * Создаёт [Database] с R2DBC пулом соединений.
 * JDBC URL автоматически преобразуется в R2DBC URL.
 * [jdbcUrl] — JDBC URL вида `jdbc:postgresql://host:port/db`,
 * [user] и [password] — учётные данные пользователя БД.
 */
fun createDatabase(
    jdbcUrl: String,
    user: String,
    password: String,
): Database {
    val r2dbcUrl = jdbcUrl.replace("jdbc:postgresql", "r2dbc:postgresql")
    val options =
        ConnectionFactoryOptions
            .parse(r2dbcUrl)
            .mutate()
            .option(ConnectionFactoryOptions.USER, user)
            .option(ConnectionFactoryOptions.PASSWORD, password)
            .build()
    val pool =
        ConnectionPool(
            ConnectionPoolConfiguration
                .builder(ConnectionFactories.get(options))
                .initialSize(2)
                .maxSize(10)
                .build(),
        )
    return Database(pool)
}

fun createDatabase(dbConfig: DatabaseConfig) = createDatabase(dbConfig.url, dbConfig.user, dbConfig.password)

fun Application.jwtConfig() =
    JwtConfig(
        secret = environment.config.property("jwt.secret").getString(),
        accessTokenTtlMinutes = environment.config.property("jwt.accessTokenTtlMinutes").getString().toLong(),
        refreshTokenTtlDays = environment.config.property("jwt.refreshTokenTtlDays").getString().toLong(),
    )
