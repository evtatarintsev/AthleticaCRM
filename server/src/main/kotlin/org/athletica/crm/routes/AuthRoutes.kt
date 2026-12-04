package org.athletica.crm.routes

import com.auth0.jwt.interfaces.DecodedJWT
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.server.request.ApplicationRequest
import io.ktor.server.request.header
import io.ktor.server.response.ResponseCookies
import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.AuthApi
import org.athletica.crm.api.generated.models.AuthBranchesRequest
import org.athletica.crm.api.generated.models.AuthBranchesResponse
import org.athletica.crm.api.generated.models.BranchDetailResponse
import org.athletica.crm.api.generated.models.ConfirmEmailRequest
import org.athletica.crm.api.generated.models.ConfirmEmailResponse
import org.athletica.crm.api.generated.models.EmailConfirmationStatus
import org.athletica.crm.api.generated.models.ForgotPasswordRequest
import org.athletica.crm.api.generated.models.LoginRequest
import org.athletica.crm.api.generated.models.LoginResponse
import org.athletica.crm.api.generated.models.ResetPasswordRequest
import org.athletica.crm.api.generated.models.SessionListResponse
import org.athletica.crm.api.generated.models.SignUpRequest
import org.athletica.crm.api.generated.models.SwitchBranchRequest
import org.athletica.crm.api.generated.models.TerminateSessionRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.auth.AuthenticatedUser
import org.athletica.crm.core.entityids.AuthSessionId
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toAuthSessionId
import org.athletica.crm.core.entityids.toBranchId
import org.athletica.crm.core.entityids.toUserId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.SessionRevoked
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.auth.Auth
import org.athletica.crm.domain.auth.AuthSessions
import org.athletica.crm.domain.auth.ConfirmResult
import org.athletica.crm.domain.auth.EmailVerifications
import org.athletica.crm.domain.auth.IssuedSession
import org.athletica.crm.domain.auth.PasswordResets
import org.athletica.crm.domain.auth.SignUp
import org.athletica.crm.domain.branch.Branches
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.auth.SessionListQuery
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.security.UserNotFound
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.Transaction
import kotlin.time.Duration
import kotlin.uuid.Uuid

/**
 * Реализация [AuthApi]: вход, регистрация, обновление токенов, подтверждение почты и сброс пароля — без
 * токена; выход, сеансы пользователя из [sessions] (проекция [views]), его филиалы из [branches] и смена
 * филиала — под токеном сотрудника. Выпущенные токены уходят и в cookie (с `Secure` при [secureCookies]),
 * и в тело ответа.
 */
context(db: Database, jwtConfig: JwtConfig)
fun authApi(
    auth: Auth,
    emailVerifications: EmailVerifications,
    passwordResets: PasswordResets,
    sessions: AuthSessions,
    branches: Branches,
    views: ReadViews,
    secureCookies: Boolean,
): AuthApi =
    object : AuthApi {
        override suspend fun confirmEmail(call: RoutingCall, body: ConfirmEmailRequest): ConfirmEmailResponse {
            val result = db.transaction { emailVerifications.confirm(body.token, call.langFromRequest(), call.request.clientIp()) }
            return ConfirmEmailResponse(
                when (result) {
                    ConfirmResult.CONFIRMED -> EmailConfirmationStatus.CONFIRMED
                    ConfirmResult.ALREADY_CONFIRMED -> EmailConfirmationStatus.ALREADY_CONFIRMED
                },
            )
        }

        override suspend fun forgotPassword(call: RoutingCall, body: ForgotPasswordRequest) {
            db.transaction { passwordResets.request(body.email, call.langFromRequest()) }
        }

        override suspend fun resetPassword(call: RoutingCall, body: ResetPasswordRequest) {
            db.transaction { passwordResets.reset(body.token, body.newPassword, call.langFromRequest(), call.request.clientIp()) }
        }

        override suspend fun branches(call: RoutingCall, body: AuthBranchesRequest): AuthBranchesResponse =
            countingFailures(auth, body.username) {
                db.transaction {
                    val available = auth.availableBranches(body.username, body.password, call.langFromRequest(), call.request.clientIp())
                    AuthBranchesResponse(available.map { BranchDetailResponse(it.id, it.name) })
                }
            }

        override suspend fun signUp(call: RoutingCall, body: SignUpRequest): LoginResponse =
            call.tokens(secureCookies) {
                db.transaction {
                    val user =
                        auth.signup(
                            SignUp(body.companyName, body.userName, body.login, body.password, body.timezone.value, body.currency),
                            call.langFromRequest(),
                            call.request.clientIp(),
                        )
                    user to call.newSession(sessions, user)
                }
            }

        override suspend fun login(call: RoutingCall, body: LoginRequest): LoginResponse =
            call.tokens(secureCookies) {
                countingFailures(auth, body.username) {
                    db.transaction {
                        val user = auth.login(body.username, body.password, body.branchId, call.langFromRequest(), call.request.clientIp())
                        user to call.newSession(sessions, user)
                    }
                }
            }

        override suspend fun refreshToken(call: RoutingCall): LoginResponse =
            call.tokens(secureCookies) {
                val token = call.request.refreshToken().verifiedJwtToken(jwtConfig)
                val (userId, branchId) = token.userIdAndBranchClaim()
                val (sessionId, jti) = token.sessionAndJtiClaim()
                db.transaction {
                    sessions
                        .rotate(sessionId, jti, call.request.clientIp(), jwtConfig.now())
                        ?.let { auth.userById(userId, branchId) to it }
                } ?: throw CommonDomainError("SESSION_REVOKED", "Session is revoked")
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun logout(call: RoutingCall) {
            db.transaction { auth.logout() }
            call.response.cookies.clearJwtCookies(secureCookies)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessions(call: RoutingCall): SessionListResponse = db.transaction { views.sessionList.list(SessionListQuery(ctx.employee.id, jwtConfig.now(), jwtConfig.refreshTokenTtl)) }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessionsTerminate(call: RoutingCall, body: TerminateSessionRequest) {
            ensure(body.sessionId != ctx.sessionId) {
                CommonDomainError("CANNOT_TERMINATE_CURRENT_SESSION", Messages.CannotTerminateCurrentSession.localize())
            }
            db.transaction { sessions.delete(body.sessionId, ctx.userId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessionsTerminateOthers(call: RoutingCall) {
            db.transaction { sessions.deleteOthers(ctx.userId, ctx.sessionId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun myBranches(call: RoutingCall): AuthBranchesResponse = db.transaction { AuthBranchesResponse(branches.list().map { BranchDetailResponse(it.id, it.name) }) }

        context(ctx: EmployeeRequestContext)
        override suspend fun switchBranch(call: RoutingCall, body: SwitchBranchRequest): LoginResponse {
            val sessionId = ctx.sessionId ?: throw SessionRevoked()
            return call.tokens(secureCookies) { db.transaction { auth.switchBranch(body.branchId) to sessions.reissue(sessionId, jwtConfig.now()) } }
        }
    }

/**
 * Выполняет проверку пароля [block]; неверный пароль для [username] засчитывается в [auth] отдельной
 * транзакцией — транзакция [block] откатывается вместе с ошибкой — и ошибка уходит дальше.
 */
context(db: Database)
private suspend inline fun <T> countingFailures(auth: Auth, username: String, block: () -> T): T =
    try {
        block()
    } catch (e: UserNotFound) {
        db.transaction { auth.recordFailedLogin(username) }
        throw e
    }

/**
 * Выполняет [block] и выпускает новые JWT-токены пользователя в его сессии: ставит их в cookie
 * (с `Secure` при [secure]) и возвращает [LoginResponse].
 */
context(jwtConfig: JwtConfig)
private suspend inline fun RoutingCall.tokens(secure: Boolean, block: () -> Pair<AuthenticatedUser, IssuedSession>): LoginResponse {
    val (user, session) = block()
    val newAccessToken = jwtConfig.makeAccessToken(user, session.id)
    val newRefreshToken = jwtConfig.makeRefreshToken(user.id, user.branchId, session)
    response.cookies.setJwtCookies(newAccessToken, newRefreshToken, secure)
    return LoginResponse(accessToken = newAccessToken, refreshToken = newRefreshToken)
}

/**
 * Верифицирует JWT-токен с помощью [jwtConfig].
 * Возвращает декодированный токен; если подпись невалидна либо токен истёк — поднимает ошибку.
 */
fun String.verifiedJwtToken(jwtConfig: JwtConfig): DecodedJWT =
    runCatching { jwtConfig.verifier.verify(this) }
        .getOrNull() ?: throw CommonDomainError("INVALID_REFRESH_TOKEN", "Refresh token is missing or invalid")

/**
 * Извлекает refresh-токен из запроса.
 * Сначала ищет в заголовке `X-Refresh-Token`, затем в cookie [JwtConfig.COOKIE_REFRESH_TOKEN].
 * Возвращает токен; если он отсутствует — поднимает ошибку.
 */
fun ApplicationRequest.refreshToken(): String =
    call.request.header("X-Refresh-Token")
        ?: call.request.cookies[JwtConfig.COOKIE_REFRESH_TOKEN]
        ?: throw CommonDomainError("INVALID_REFRESH_TOKEN", "Refresh token is missing or invalid")

/**
 * Извлекает идентификатор пользователя и филиал из claim-ов токена.
 * Проверяет, что тип токена — [JwtConfig.TYPE_REFRESH], иначе поднимает ошибку.
 */
fun DecodedJWT.userIdAndBranchClaim(): Pair<UserId, BranchId> {
    if (getClaim(JwtConfig.CLAIM_TYPE).asString() != JwtConfig.TYPE_REFRESH) {
        throw CommonDomainError("INVALID_REFRESH_TOKEN", "Refresh token is missing or invalid")
    }
    val userId = Uuid.parse(getClaim(JwtConfig.CLAIM_USER_ID).asString()).toUserId()
    val branchId = Uuid.parse(getClaim(JwtConfig.CLAIM_BRANCH_ID).asString()).toBranchId()
    return userId to branchId
}

/**
 * Открывает в [sessions] новую сессию пользователя [user] с User-Agent и IP этого запроса;
 * заодно удаляет его сессии, неактивные дольше срока жизни refresh токена.
 */
context(tr: Transaction, jwtConfig: JwtConfig)
suspend fun RoutingCall.newSession(sessions: AuthSessions, user: AuthenticatedUser): IssuedSession {
    val now = jwtConfig.now()
    return sessions.new(user.id, user.orgId, request.header(HttpHeaders.UserAgent), request.clientIp(), now, now - jwtConfig.refreshTokenTtl)
}

/**
 * Извлекает из refresh токена сессию и идентификатор самого токена (`jti`).
 * Токен без них поднимает ошибку.
 */
fun DecodedJWT.sessionAndJtiClaim(): Pair<AuthSessionId, Uuid> {
    val sessionId = getClaim(JwtConfig.CLAIM_SESSION_ID).asString()?.let { Uuid.parseOrNull(it) }
    val jti = id?.let { Uuid.parseOrNull(it) }
    if (sessionId == null || jti == null) {
        throw CommonDomainError("SESSION_REVOKED", "Session is revoked")
    }
    return sessionId.toAuthSessionId() to jti
}

/**
 * Устанавливает HttpOnly cookies с JWT токенами [accessToken] и [refreshToken].
 * Cookies живут столько же, сколько токены ([JwtConfig.accessTokenTtl], [JwtConfig.refreshTokenTtl]):
 * без `Max-Age` они сессионные, и мобильные браузеры теряют их при выгрузке вкладки из памяти.
 * При [secure] браузер отправляет их только по HTTPS.
 */
context(jwtConfig: JwtConfig)
fun ResponseCookies.setJwtCookies(
    accessToken: String,
    refreshToken: String,
    secure: Boolean,
) {
    append(jwtCookie(JwtConfig.COOKIE_ACCESS_TOKEN, accessToken, jwtConfig.accessTokenTtl, "/", secure))
    append(jwtCookie(JwtConfig.COOKIE_REFRESH_TOKEN, refreshToken, jwtConfig.refreshTokenTtl, REFRESH_TOKEN_COOKIE_PATH, secure))
}

/** Удаляет cookies с JWT токенами (используется при logout); [secure] — как при установке. */
fun ResponseCookies.clearJwtCookies(secure: Boolean) {
    append(jwtCookie(JwtConfig.COOKIE_ACCESS_TOKEN, "", Duration.ZERO, "/", secure))
    append(jwtCookie(JwtConfig.COOKIE_REFRESH_TOKEN, "", Duration.ZERO, REFRESH_TOKEN_COOKIE_PATH, secure))
}

/**
 * HttpOnly cookie [name] со значением [value], временем жизни [maxAge] и путём [path];
 * при [secure] — только для HTTPS. Нулевой [maxAge] велит браузеру удалить cookie.
 */
private fun jwtCookie(
    name: String,
    value: String,
    maxAge: Duration,
    path: String,
    secure: Boolean,
): Cookie =
    Cookie(
        name = name,
        value = value,
        maxAge = maxAge.inWholeSeconds.toInt(),
        httpOnly = true,
        secure = secure,
        path = path,
        extensions = mapOf("SameSite" to "Strict"),
    )

/** Путь, на который браузер отправляет cookie с refresh токеном. */
private const val REFRESH_TOKEN_COOKIE_PATH = "/api/auth/refresh-token"
