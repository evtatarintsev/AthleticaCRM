package org.athletica.crm.routes

import com.auth0.jwt.interfaces.Payload
import io.ktor.server.auth.jwt.JWTPrincipal
import io.ktor.server.auth.principal
import io.ktor.server.request.ApplicationRequest
import io.ktor.server.request.header
import io.ktor.server.routing.RoutingCall
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toAuthSessionId
import org.athletica.crm.core.entityids.toBranchId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.core.entityids.toOrgId
import org.athletica.crm.core.entityids.toUserId
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.errors.EmployeeBlocked
import org.athletica.crm.core.errors.SessionRevoked
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.auth.AuthSessions
import org.athletica.crm.domain.employees.EmployeeAccess
import org.athletica.crm.domain.employees.EmployeePresence
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.org.Organizations
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.storage.Database
import kotlin.time.Clock
import kotlin.uuid.Uuid

/** Имя провайдера аутентификации сотрудников — имя схемы `EmployeeJwt` в спеке. */
const val EMPLOYEE_JWT = "EmployeeJwt"

/**
 * Определяет язык из заголовка `Accept-Language` (RFC 7231).
 * Берёт первый тег с наивысшим приоритетом и сопоставляет с поддерживаемыми [Lang].
 * Если заголовок отсутствует или язык не поддерживается — возвращает [Lang.default()].
 */
fun RoutingCall.langFromRequest(): Lang {
    val header = request.header("Accept-Language") ?: return Lang.default()
    val primaryTag =
        header
            .splitToSequence(",")
            .map { it.trim().substringBefore(";").substringBefore("-").lowercase() }
            .firstOrNull() ?: return Lang.default()
    return Lang.entries.firstOrNull { it.code == primaryTag } ?: Lang.default()
}

/**
 * Собирает [EmployeeRequestContext] из JWT-токена и заголовков запроса.
 * Извлекает [UserId], [EmployeeId] и [OrgId] из claims токена, язык — из `Accept-Language`,
 * IP-адрес клиента — [clientIp].
 * Заблокированный сотрудник получает [EmployeeBlocked], а токен завершённой сессии из [sessions] или
 * несуществующего сотрудника — [SessionRevoked] (оба HTTP 401); активность сотрудника отмечается в [presence] в транзакции
 * контекста моментом [clock], независимо от исхода самого запроса.
 */
suspend fun RoutingCall.contextFromRequest(
    db: Database,
    employees: Employees,
    organizations: Organizations,
    presence: EmployeePresence,
    sessions: AuthSessions,
    clock: Clock,
): EmployeeRequestContext {
    val principal = principal<JWTPrincipal>()!!
    val userId = principal.payload.claimAsUuid(JwtConfig.CLAIM_USER_ID).toUserId()
    val orgId = principal.payload.claimAsUuid(JwtConfig.CLAIM_ORG_ID).toOrgId()
    val branchId = principal.payload.claimAsUuid(JwtConfig.CLAIM_BRANCH_ID).toBranchId()
    val employeeId = principal.payload.claimAsUuid(JwtConfig.CLAIM_EMPLOYEE_ID).toEmployeeId()
    val sessionId = principal.payload.claimAsUuid(JwtConfig.CLAIM_SESSION_ID).toAuthSessionId()
    val (currency, employee) =
        db.transaction {
            context(SystemContexts.forOrg(orgId)) {
                val employee =
                    try {
                        employees.byId(employeeId)
                    } catch (_: DomainError) {
                        throw SessionRevoked()
                    }
                ensure(employee.access !is EmployeeAccess.Blocked) { EmployeeBlocked() }
                sessions.requireActive(sessionId, userId)
                presence.touch(employeeId, clock.now())
                organizations.current().currency to employee
            }
        }
    return EmployeeRequestContext(
        userId = userId,
        orgId = orgId,
        branchId = branchId,
        lang = langFromRequest(),
        username = principal.payload.getClaim(JwtConfig.CLAIM_USERNAME).asString(),
        clientIp = request.clientIp(),
        currency = currency,
        employee = employee,
        sessionId = sessionId,
    )
}

fun Payload.claimAsUuid(claim: String) = Uuid.parse(getClaim(claim).asString())

/**
 * IP клиента: последний адрес `X-Forwarded-For` — его дописывает наш nginx (`$proxy_add_x_forwarded_for`),
 * а начало заголовка клиент может подделать. Без заголовка — адрес соединения.
 */
fun ApplicationRequest.clientIp(): String? = header("X-Forwarded-For")?.substringAfterLast(',')?.trim()?.ifEmpty { null } ?: local.remoteAddress
