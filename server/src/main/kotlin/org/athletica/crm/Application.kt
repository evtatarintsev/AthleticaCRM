package org.athletica.crm

import com.github.ajalt.clikt.command.main
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.auth.HttpAuthHeader
import io.ktor.http.auth.parseAuthorizationHeader
import io.ktor.http.cio.ParserException
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationStopped
import io.ktor.server.application.install
import io.ktor.server.auth.Authentication
import io.ktor.server.auth.jwt.JWTPrincipal
import io.ktor.server.auth.jwt.jwt
import io.ktor.server.plugins.BadRequestException
import io.ktor.server.plugins.ContentTransformationException
import io.ktor.server.plugins.calllogging.CallLogging
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.request.ApplicationRequest
import io.ktor.server.request.header
import io.ktor.server.request.isMultipart
import io.ktor.server.response.respond
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.route
import io.ktor.server.routing.routing
import io.ktor.util.logging.KtorSimpleLogger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import liquibase.Liquibase
import liquibase.database.DatabaseFactory
import liquibase.database.jvm.JdbcConnection
import liquibase.resource.ClassLoaderResourceAccessor
import org.athletica.crm.admin.athleticaCommand
import org.athletica.crm.api.generated.assistantRoutes
import org.athletica.crm.api.generated.attendanceLabelsRoutes
import org.athletica.crm.api.generated.attendanceRoutes
import org.athletica.crm.api.generated.auditRoutes
import org.athletica.crm.api.generated.authRoutes
import org.athletica.crm.api.generated.branchesRoutes
import org.athletica.crm.api.generated.cashAccountsRoutes
import org.athletica.crm.api.generated.cashArticlesRoutes
import org.athletica.crm.api.generated.channelsRoutes
import org.athletica.crm.api.generated.clientAppAdminRoutes
import org.athletica.crm.api.generated.clientAppAuthRoutes
import org.athletica.crm.api.generated.clientAppRoutes
import org.athletica.crm.api.generated.clientImportRoutes
import org.athletica.crm.api.generated.clientNotesRoutes
import org.athletica.crm.api.generated.clientsRoutes
import org.athletica.crm.api.generated.customFieldsRoutes
import org.athletica.crm.api.generated.disciplinesRoutes
import org.athletica.crm.api.generated.employeesRoutes
import org.athletica.crm.api.generated.financeRoutes
import org.athletica.crm.api.generated.groupsRoutes
import org.athletica.crm.api.generated.hallsRoutes
import org.athletica.crm.api.generated.helpRoutes
import org.athletica.crm.api.generated.homeRoutes
import org.athletica.crm.api.generated.leadSourcesRoutes
import org.athletica.crm.api.generated.membershipsRoutes
import org.athletica.crm.api.generated.messagingRoutes
import org.athletica.crm.api.generated.models.ErrorResponse
import org.athletica.crm.api.generated.notificationsRoutes
import org.athletica.crm.api.generated.orgBalanceRoutes
import org.athletica.crm.api.generated.orgRoutes
import org.athletica.crm.api.generated.paymentsRoutes
import org.athletica.crm.api.generated.profileRoutes
import org.athletica.crm.api.generated.publicScheduleRoutes
import org.athletica.crm.api.generated.reportsRoutes
import org.athletica.crm.api.generated.rolesRoutes
import org.athletica.crm.api.generated.salesRoutes
import org.athletica.crm.api.generated.scheduleRoutes
import org.athletica.crm.api.generated.scheduleWidgetsRoutes
import org.athletica.crm.api.generated.sessionsRoutes
import org.athletica.crm.api.generated.sportCatalogRoutes
import org.athletica.crm.api.generated.tariffsRoutes
import org.athletica.crm.api.generated.tasksRoutes
import org.athletica.crm.api.generated.uploadsRoutes
import org.athletica.crm.api.generated.userDisplaySettingsRoutes
import org.athletica.crm.assistant.assistantApi
import org.athletica.crm.core.ClientAccountContext
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.errors.EmployeeBlocked
import org.athletica.crm.core.errors.SessionRevoked
import org.athletica.crm.routes.CLIENT_JWT
import org.athletica.crm.routes.ClientAppAuthRoutes
import org.athletica.crm.routes.ClientAppRoutes
import org.athletica.crm.routes.EMPLOYEE_JWT
import org.athletica.crm.routes.attendanceApi
import org.athletica.crm.routes.attendanceLabelsApi
import org.athletica.crm.routes.auditApi
import org.athletica.crm.routes.authApi
import org.athletica.crm.routes.branchesApi
import org.athletica.crm.routes.cashAccountsApi
import org.athletica.crm.routes.cashArticlesApi
import org.athletica.crm.routes.channelsApi
import org.athletica.crm.routes.checkoutRoutes
import org.athletica.crm.routes.clientAccountContext
import org.athletica.crm.routes.clientAppAdminApi
import org.athletica.crm.routes.clientAppAuthHeader
import org.athletica.crm.routes.clientAppPrincipal
import org.athletica.crm.routes.clientImportApi
import org.athletica.crm.routes.clientNotesApi
import org.athletica.crm.routes.clientsApi
import org.athletica.crm.routes.contextFromRequest
import org.athletica.crm.routes.customFieldsApi
import org.athletica.crm.routes.disciplinesApi
import org.athletica.crm.routes.displaySettingsApi
import org.athletica.crm.routes.employeesApi
import org.athletica.crm.routes.financeApi
import org.athletica.crm.routes.groupsApi
import org.athletica.crm.routes.hallsApi
import org.athletica.crm.routes.helpApi
import org.athletica.crm.routes.homeApi
import org.athletica.crm.routes.leadSourcesApi
import org.athletica.crm.routes.membershipsApi
import org.athletica.crm.routes.messagingApi
import org.athletica.crm.routes.notificationsApi
import org.athletica.crm.routes.orgApi
import org.athletica.crm.routes.orgBalanceApi
import org.athletica.crm.routes.paymentsApi
import org.athletica.crm.routes.profileApi
import org.athletica.crm.routes.publicScheduleApi
import org.athletica.crm.routes.reportsApi
import org.athletica.crm.routes.rolesApi
import org.athletica.crm.routes.salesApi
import org.athletica.crm.routes.scheduleApi
import org.athletica.crm.routes.scheduleWidgetsApi
import org.athletica.crm.routes.sessionsApi
import org.athletica.crm.routes.sportCatalogApi
import org.athletica.crm.routes.tariffsApi
import org.athletica.crm.routes.tasks.tasksApi
import org.athletica.crm.routes.testHooksRoutes
import org.athletica.crm.routes.uploadsApi
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.storage.InvalidValue
import org.athletica.crm.storage.asUuid
import java.sql.DriverManager
import kotlin.context
import kotlin.time.Duration.Companion.hours

private val logger = KtorSimpleLogger("org.athletica.crm.Application")

/**
 * JSON сервера для тел запросов и ответов.
 * `encodeDefaults = true`: поля со значением по умолчанию всегда попадают в ответ,
 * поэтому в контрактах веб-клиента они обязательны.
 */
val serverJson =
    Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

/** Точка входа: разбирает аргументы и передаёт управление выбранной подкоманде. */
fun main(args: Array<String>): Unit = runBlocking { athleticaCommand().main(args) }

/** Модуль приложения: инициализирует конфигурацию, запускает миграции и настраивает плагины. */
fun Application.module() {
    val di = di()

    runMigrations(di.databaseConfig)

    CoroutineScope(Dispatchers.Default + SupervisorJob()).apply {
        launch {
            di.emailDispatcher.dispatchPending()
        }
        launch {
            di.eventWorker.run()
        }
        // с тестовыми хуками периодические задачи запускает стенд (`/api/test/jobs/run`), а не таймер
        if (di.testHooksToken.isBlank()) {
            launch {
                di.membershipScheduler.run()
            }
            launch {
                di.overdueJournalScheduler.run()
            }
            launch {
                syncSchedulesDaily(di)
            }
        }
        launch {
            di.messageDispatcher.dispatchPending()
        }
        launch {
            di.telegramPolling.run()
        }
        monitor.subscribe(ApplicationStopped) {
            cancel()
        }
    }

    context(di) {
        configureServer()
    }
}

/**
 * Устанавливает плагины и маршруты без запуска миграций.
 * Выделена отдельно для возможности тестирования без подключения к БД.
 */
context(di: Di)
fun Application.configureServer() {
    monitor.subscribe(ApplicationStopped) {
        di.assistantConnection.close()
        di.photoRecognizer.close()
        di.backgroundScope.cancel()
    }
    install(CallLogging)

    install(StatusPages) {
        exception<Throwable> { call, cause ->
            when (cause) {
                is EmployeeBlocked, is SessionRevoked -> call.respond(HttpStatusCode.Unauthorized, "Token expired or invalid")
                is DomainError -> call.respond(HttpStatusCode.BadRequest, ErrorResponse(code = cause.code, message = cause.message))
                is InvalidValue -> {
                    logger.warn("Rejected value: {}", cause.message)
                    call.respond(HttpStatusCode.BadRequest, ErrorResponse(code = cause.code, message = "Invalid value"))
                }
                is ParserException if call.request.isMultipart() -> call.respond(HttpStatusCode.BadRequest, ErrorResponse(code = "INVALID_REQUEST", message = "Invalid request"))
                is BadRequestException, is ContentTransformationException -> call.respond(HttpStatusCode.BadRequest, ErrorResponse(code = "INVALID_REQUEST", message = "Invalid request"))
                else -> {
                    logger.error("Unhandled exception", cause)
                    call.respond(
                        HttpStatusCode.InternalServerError,
                        ErrorResponse(code = "INTERNAL_ERROR", message = "Something went wrong"),
                    )
                }
            }
        }
        status(HttpStatusCode.NotFound) { call, _ ->
            call.respond(
                HttpStatusCode.NotFound,
                ErrorResponse(code = "NOT_FOUND", message = "Resource not found"),
            )
        }
    }

    install(ContentNegotiation) {
        json(serverJson)
    }

    install(Authentication) {
        jwt(EMPLOYEE_JWT) {
            authHeader { call -> call.request.httpAuthHeader() }
            verifier(di.jwtConfig.verifier)
            validate { credential ->
                val type = credential.payload.getClaim(JwtConfig.CLAIM_TYPE).asString()
                val sessionId = credential.payload.getClaim(JwtConfig.CLAIM_SESSION_ID).asString()
                if (type == JwtConfig.TYPE_ACCESS && sessionId != null) JWTPrincipal(credential.payload) else null
            }
            challenge { _, _ ->
                call.respond(HttpStatusCode.Unauthorized, "Token expired or invalid")
            }
        }
        jwt(CLIENT_JWT) {
            authHeader { call -> call.request.clientAppAuthHeader() }
            verifier(di.clientAppJwtConfig.verifier)
            validate { credential ->
                clientAppPrincipal(credential.payload) { sessionId, accountId ->
                    try {
                        di.database.transaction { di.clientAppSessions.isActive(sessionId, accountId) }
                    } catch (_: AppError) {
                        false
                    }
                }
            }
            challenge { _, _ ->
                call.respond(HttpStatusCode.Unauthorized, "Token expired or invalid")
            }
        }
    }
    val employee: suspend (RoutingCall) -> EmployeeRequestContext = {
        it.contextFromRequest(di.database, di.employees, di.organizations, di.employeePresence, di.authSessions, di.clock)
    }
    val clientAccount: suspend (RoutingCall) -> ClientAccountContext = { it.clientAccountContext() }
    context(di.database, di.audit, di.clock) {
        routing {
            // Webhook ЮKassa — вне спеки и без аутентификации: вызывается платёжным шлюзом напрямую
            route("/api") {
                checkoutRoutes(di.database, di.payments, di.orgBalances, di.paymentGateway)
            }
            // тестовые хуки стенда e2e — вне спеки, только при заданном токене
            if (di.testHooksToken.isNotBlank()) {
                testHooksRoutes(di.testHooksToken)
            }

            // маршруты спеки typespec/main.tsp: префикс /api и аутентификация генерируются вместе с ними
            clientAppRoutes(
                ClientAppRoutes(
                    di.database,
                    di.views,
                    di.clientAppConnections,
                    di.clientAppAccesses,
                    di.clientAppAbsenceNotices,
                    di.medicalCertificateActions,
                    di.minio,
                    di.clientAppConfig,
                    di.clock,
                ),
                clientAccount,
            )
            clientAppAuthRoutes(
                ClientAppAuthRoutes(
                    di.database,
                    di.views,
                    di.clientAppSignIn,
                    di.clientAppAccountDeletion,
                    di.verificationCodeDelivery,
                    di.backgroundScope,
                    di.clientAppJwtConfig,
                    di.clientAppConfig,
                ),
                clientAccount,
            )
            publicScheduleRoutes(publicScheduleApi(di.views))
            context(di.jwtConfig) {
                authRoutes(authApi(di.auth, di.emailVerifications, di.passwordResets, di.authSessions, di.branches, di.views, di.secureCookies), employee)
                employeesRoutes(employeesApi(di.employees, di.views), employee)
            }
            context(di.minio) {
                clientImportRoutes(clientImportApi(di.clients, di.clientPayments, di.leadSources, di.customFieldDefinitions), employee)
                uploadsRoutes(uploadsApi(), employee)
                tasksRoutes(tasksApi(di.tasks, di.employees, di.views), employee)
            }
            assistantRoutes(assistantApi(di.assistant), employee)
            clientsRoutes(
                clientsApi(
                    di.clients,
                    di.views,
                    di.enrollments,
                    di.customFieldDefinitions,
                    di.clientContacts,
                    di.orgCalendar,
                    di.medicalCertificateActions,
                    di.minio,
                ),
                employee,
            )
            financeRoutes(financeApi(di.clientPayments, di.cashOperations, di.clients, di.orgCalendar, di.views), employee)
            cashAccountsRoutes(cashAccountsApi(di.cashAccounts, di.views), employee)
            cashArticlesRoutes(cashArticlesApi(di.cashArticles, di.views), employee)
            salesRoutes(salesApi(di.clientPayments, di.saleActions, di.sales, di.orgCalendar, di.views), employee)
            reportsRoutes(reportsApi(di.orgCalendar, di.views), employee)
            clientNotesRoutes(clientNotesApi(di.clientNotes), employee)
            channelsRoutes(channelsApi(di.channelIntegrations, di.channelConfigVerifier, di.views), employee)
            clientAppAdminRoutes(clientAppAdminApi(di.clientAppAdmin, di.clientAppSettings, di.clientAppAccesses, di.views), employee)
            messagingRoutes(
                messagingApi(
                    di.channelIntegrations,
                    di.conversations,
                    di.conversationReadStates,
                    di.clients,
                    di.deliveries,
                    di.inboundStores,
                    di.views,
                ),
                employee,
            )
            groupsRoutes(groupsApi(di.groups, di.employees, di.groupSchedule, di.notifications, di.views, di.orgCalendar), employee)
            sessionsRoutes(sessionsApi(di.sessions, di.employees, di.views), employee)
            attendanceLabelsRoutes(attendanceLabelsApi(di.attendanceLabels), employee)
            attendanceRoutes(attendanceApi(di.sessionJournals, di.sessions, di.views), employee)
            orgRoutes(
                orgApi(di.organizations, di.attendanceControls, di.clientCardSections, di.medicalCertificateSettings, di.medicalCertificateActions),
                employee,
            )
            branchesRoutes(branchesApi(di.branches), employee)
            hallsRoutes(hallsApi(di.halls), employee)
            scheduleWidgetsRoutes(scheduleWidgetsApi(di.scheduleWidgets, di.views), employee)
            homeRoutes(homeApi(di.views, di.orgCalendar), employee)
            scheduleRoutes(scheduleApi(di.views), employee)
            disciplinesRoutes(disciplinesApi(di.disciplines), employee)
            sportCatalogRoutes(sportCatalogApi(), employee)
            helpRoutes(helpApi(di.helpArticles), employee)
            tariffsRoutes(tariffsApi(di.tariffPlans), employee)
            membershipsRoutes(membershipsApi(di.memberships, di.orgCalendar, di.views, di.clientPayments, di.sales), employee)
            leadSourcesRoutes(leadSourcesApi(di.leadSources), employee)
            customFieldsRoutes(customFieldsApi(di.customFieldDefinitions), employee)
            rolesRoutes(rolesApi(di.roles), employee)
            profileRoutes(profileApi(di.auth, di.organizations, di.orgBalances, di.emailVerifications, di.demoData != null), employee)
            orgBalanceRoutes(orgBalanceApi(di.orgBalances), employee)
            auditRoutes(auditApi(di.views), employee)
            notificationsRoutes(notificationsApi(di.notifications), employee)
            userDisplaySettingsRoutes(displaySettingsApi(di.userDisplaySettings), employee)
            paymentsRoutes(paymentsApi(di.payments, di.paymentGateway), employee)
        }
    }
}

/**
 * Запускает Liquibase миграции базы данных.
 * [url] — JDBC URL подключения к PostgreSQL, [user] и [password] — учётные данные пользователя БД.
 */
fun runMigrations(
    url: String,
    user: String,
    password: String,
) {
    val target = url.substringBefore('?')
    logger.info("Подключение к базе данных $target (пользователь $user)...")
    DriverManager.setLoginTimeout(DB_LOGIN_TIMEOUT_SECONDS)
    val connection =
        runCatching { DriverManager.getConnection(url, user, password) }
            .onFailure { logger.error("Не удалось подключиться к базе данных $target: ${it.message}") }
            .getOrThrow()
    logger.info("Подключение к базе данных установлено, применяются миграции")
    val database =
        DatabaseFactory
            .getInstance()
            .findCorrectDatabaseImplementation(JdbcConnection(connection))

    Liquibase("db/changelog/db.changelog-master.yaml", ClassLoaderResourceAccessor(), database)
        .use { it.update("") }
    logger.info("Миграции базы данных применены")
}

/** Сколько секунд ждать подключения к базе данных на старте, прежде чем упасть с ошибкой. */
private const val DB_LOGIN_TIMEOUT_SECONDS = 5

fun runMigrations(dbConfig: DatabaseConfig) = runMigrations(dbConfig.url, dbConfig.user, dbConfig.password)

/**
 * Ежедневно сверяет занятия всех организаций с расписанием ([syncAllSchedules]).
 * Запускается в фоне при старте приложения и повторяется каждые 24 часа.
 * Сверка приводит занятия в соответствие независимо от того, выполнялась ли она при изменении.
 */
private suspend fun syncSchedulesDaily(di: Di) {
    while (true) {
        try {
            di.syncAllSchedules()
        } catch (e: Exception) {
            logger.error("syncSchedulesDaily error", e)
        }
        delay(24.hours)
    }
}

/**
 * Один проход сверки занятий с расписанием по всем организациям с группами; ошибка одной
 * организации пишется в лог и не останавливает остальные.
 */
suspend fun Di.syncAllSchedules() {
    val orgIds =
        database.transaction {
            sql("SELECT DISTINCT org_id FROM groups")
                .list { row -> row.asUuid("org_id") }
        }
    orgIds.forEach { orgUuid ->
        try {
            database.transaction {
                context(SystemContexts.forOrg(OrgId(orgUuid))) {
                    scheduleSync.sync()
                }
            }
        } catch (e: Exception) {
            logger.error("Failed to sync schedule for org $orgUuid", e)
        }
    }
}

fun ApplicationRequest.httpAuthHeader(): HttpAuthHeader? = httpAuthHeaderFromHeaders() ?: httpAuthHeaderFromCookies()

fun ApplicationRequest.httpAuthHeaderFromHeaders(): HttpAuthHeader? =
    runCatching {
        header(HttpHeaders.Authorization)?.let { parseAuthorizationHeader(it) }
    }.getOrNull()

fun ApplicationRequest.httpAuthHeaderFromCookies(): HttpAuthHeader? =
    runCatching {
        cookies[JwtConfig.COOKIE_ACCESS_TOKEN]?.let { HttpAuthHeader.Single("Bearer", it) }
    }.getOrNull()
