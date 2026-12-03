package org.athletica.crm

import com.github.ajalt.clikt.command.main
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.auth.HttpAuthHeader
import io.ktor.http.auth.parseAuthorizationHeader
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationStopped
import io.ktor.server.application.install
import io.ktor.server.auth.Authentication
import io.ktor.server.auth.authenticate
import io.ktor.server.auth.jwt.JWTPrincipal
import io.ktor.server.auth.jwt.jwt
import io.ktor.server.plugins.BadRequestException
import io.ktor.server.plugins.calllogging.CallLogging
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.request.ApplicationRequest
import io.ktor.server.request.header
import io.ktor.server.response.respond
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
import org.athletica.crm.api.generated.CabinetApis
import org.athletica.crm.api.generated.cabinetRoutes
import org.athletica.crm.api.generated.models.ErrorResponse
import org.athletica.crm.assistant.assistantRoutes
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.errors.EmployeeBlocked
import org.athletica.crm.core.errors.SessionRevoked
import org.athletica.crm.routes.CLIENT_JWT
import org.athletica.crm.routes.ClientAppAuthRoutes
import org.athletica.crm.routes.ClientAppRoutes
import org.athletica.crm.routes.attendanceRoutes
import org.athletica.crm.routes.auditRoutes
import org.athletica.crm.routes.authRoutes
import org.athletica.crm.routes.authSessionsRoutes
import org.athletica.crm.routes.branchesRoutes
import org.athletica.crm.routes.channelsRoutes
import org.athletica.crm.routes.checkoutRoutes
import org.athletica.crm.routes.clientAppAdminRoutes
import org.athletica.crm.routes.clientAppAuthHeader
import org.athletica.crm.routes.clientAppPrincipal
import org.athletica.crm.routes.clientImportRoutes
import org.athletica.crm.routes.clientNotesRoutes
import org.athletica.crm.routes.clientsRoutes
import org.athletica.crm.routes.customFieldsRoutes
import org.athletica.crm.routes.disciplinesRoutes
import org.athletica.crm.routes.displaySettingsRoutes
import org.athletica.crm.routes.employeesRoutes
import org.athletica.crm.routes.financeRoutes
import org.athletica.crm.routes.groupsRoutes
import org.athletica.crm.routes.hallsRoutes
import org.athletica.crm.routes.homeRoutes
import org.athletica.crm.routes.leadSourcesRoutes
import org.athletica.crm.routes.logout
import org.athletica.crm.routes.membershipsRoutes
import org.athletica.crm.routes.messagingRoutes
import org.athletica.crm.routes.myBranchesRoute
import org.athletica.crm.routes.notificationsRoutes
import org.athletica.crm.routes.orgBalanceRoutes
import org.athletica.crm.routes.orgRoutes
import org.athletica.crm.routes.paymentRoutes
import org.athletica.crm.routes.profileRoutes
import org.athletica.crm.routes.publicScheduleRoutes
import org.athletica.crm.routes.reportsRoutes
import org.athletica.crm.routes.routeWithContext
import org.athletica.crm.routes.scheduleRoutes
import org.athletica.crm.routes.scheduleWidgetsRoutes
import org.athletica.crm.routes.sessionsRoutes
import org.athletica.crm.routes.sportCatalogRoutes
import org.athletica.crm.routes.switchBranchRoute
import org.athletica.crm.routes.tariffsRoutes
import org.athletica.crm.routes.tasks.taskRoutes
import org.athletica.crm.routes.uploadRoutes
import org.athletica.crm.security.JwtConfig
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
        launch {
            di.membershipScheduler.run()
        }
        launch {
            di.overdueJournalScheduler.run()
        }
        launch {
            syncSchedulesDaily(di)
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
                is BadRequestException -> call.respond(HttpStatusCode.BadRequest, ErrorResponse(code = "INVALID_REQUEST", message = "Invalid request"))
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
        jwt("auth-jwt") {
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
    context(di.database, di.audit) {
        routing {
            // кабинет клиента: маршруты генерируются из спеки вместе с префиксом /api
            cabinetRoutes(
                object : CabinetApis {
                    override val clientApp =
                        ClientAppRoutes(
                            di.database,
                            di.views,
                            di.clientAppConnections,
                            di.clientAppAccesses,
                            di.clientAppAbsenceNotices,
                            di.medicalCertificateActions,
                            di.minio,
                            di.clientAppConfig,
                        )
                    override val clientAppAuth =
                        ClientAppAuthRoutes(
                            di.database,
                            di.views,
                            di.clientAppSignIn,
                            di.clientAppAccountDeletion,
                            di.verificationCodeDelivery,
                            di.backgroundScope,
                            di.clientAppJwtConfig,
                            di.clientAppConfig,
                        )
                },
            )
            route("/api") {
                // Webhook ЮKassa — ВНЕ JWT-авторизации: вызывается платёжным шлюзом напрямую
                checkoutRoutes(di.database, di.payments, di.orgBalances, di.yookassaConfig)
                // Публичное расписание виджета — ВНЕ JWT-авторизации: открывается посетителем сайта клуба
                publicScheduleRoutes(di.database, di.views)

                context(di.jwtConfig) {
                    authRoutes(di.auth, di.emailVerifications, di.passwordResets, di.authSessions)
                }
                authenticate("auth-jwt") {
                    routeWithContext(di) {
                        assistantRoutes(di.assistant)
                        logout(di.auth)
                        context(di.jwtConfig) {
                            switchBranchRoute(di.auth, di.authSessions)
                            authSessionsRoutes(di.authSessions, di.views)
                        }
                        context(di.branches) {
                            myBranchesRoute()
                        }
                        clientsRoutes(
                            di.clients,
                            di.views,
                            di.employees,
                            di.enrollments,
                            di.customFieldDefinitions,
                            di.clientContacts,
                            di.orgCalendar,
                            di.medicalCertificateActions,
                            di.minio,
                        )
                        financeRoutes(di.clientPayments, di.saleActions, di.cashOperations, di.cashAccounts, di.cashArticles, di.sales, di.clients, di.orgCalendar, di.views)
                        reportsRoutes(di.orgCalendar, di.views)
                        clientNotesRoutes(di.clientNotes)
                        channelsRoutes(di.channelIntegrations, di.channelConfigVerifier, di.views)
                        clientAppAdminRoutes(di.clientAppAdmin, di.clientAppSettings, di.clientAppAccesses, di.views)
                        messagingRoutes(
                            di.channelIntegrations,
                            di.conversations,
                            di.conversationReadStates,
                            di.clients,
                            di.deliveries,
                            di.inboundStores,
                            di.views,
                        )
                        context(di.minio) {
                            clientImportRoutes(di.clients, di.clientPayments, di.leadSources, di.customFieldDefinitions)
                        }
                        groupsRoutes(di.groups, di.employees, di.groupSchedule, di.notifications, di.views)
                        sessionsRoutes(di.sessions, di.employees, di.views)
                        attendanceRoutes(di.attendanceLabels, di.sessionJournals, di.sessions, di.views)
                        orgRoutes(di.organizations, di.attendanceControls, di.clientCardSections, di.medicalCertificateSettings, di.medicalCertificateActions)
                        branchesRoutes(di.branches)
                        hallsRoutes(di.halls)
                        scheduleWidgetsRoutes(di.scheduleWidgets, di.views)
                        homeRoutes(di.views)
                        scheduleRoutes(di.views)
                        disciplinesRoutes(di.disciplines)
                        sportCatalogRoutes()
                        tariffsRoutes(di.tariffPlans)
                        membershipsRoutes(di.memberships, di.orgCalendar, di.views, di.clientPayments, di.sales)
                        leadSourcesRoutes(di.leadSources)
                        customFieldsRoutes(di.customFieldDefinitions)
                        context(di.jwtConfig) {
                            employeesRoutes(di.employees, di.roles, di.views)
                        }
                        profileRoutes(di.auth, di.organizations, di.orgBalances, di.emailVerifications, di.demoData != null)
                        orgBalanceRoutes(di.orgBalances)
                        context(di.minio) {
                            uploadRoutes()
                        }
                        auditRoutes(di.views)
                        notificationsRoutes(di.notifications)
                        displaySettingsRoutes(di.userDisplaySettings)
                        context(di.minio) {
                            taskRoutes(di.tasks, di.employees, di.views)
                        }
                        paymentRoutes(di.payments, di.paymentGateway)
                    }
                }
            }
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
 * Ежедневно сверяет занятия всех организаций с расписанием.
 * Запускается в фоне при старте приложения и повторяется каждые 24 часа.
 * Сверка приводит занятия в соответствие независимо от того, выполнялась ли она при изменении.
 */
private suspend fun syncSchedulesDaily(di: Di) {
    while (true) {
        try {
            val orgIds =
                di.database.transaction {
                    sql("SELECT DISTINCT org_id FROM groups")
                        .list { row -> row.asUuid("org_id") }
                }
            orgIds.forEach { orgUuid ->
                try {
                    di.database.transaction {
                        context(SystemContexts.forOrg(OrgId(orgUuid))) {
                            di.scheduleSync.sync()
                        }
                    }
                } catch (e: Exception) {
                    logger.error("Failed to sync schedule for org $orgUuid", e)
                }
            }
        } catch (e: Exception) {
            logger.error("syncSchedulesDaily error", e)
        }
        delay(24.hours)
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
