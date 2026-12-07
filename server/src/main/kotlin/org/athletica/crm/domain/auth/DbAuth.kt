package org.athletica.crm.domain.auth

import io.r2dbc.spi.Row
import jakarta.mail.internet.InternetAddress
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.PasswordHash
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.auth.AuthenticatedUser
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.HallId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.core.entityids.toOrgId
import org.athletica.crm.core.entityids.toUserId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.attendance.DefaultAttendanceLabels
import org.athletica.crm.domain.branch.Branches
import org.athletica.crm.domain.casharticles.seedCashArticles
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.leadSource.DefaultLeadSources
import org.athletica.crm.domain.org.Organizations
import org.athletica.crm.domain.settings.UserDisplaySettings
import org.athletica.crm.domain.uploads.uploadInOrg
import org.athletica.crm.i18n.Messages
import org.athletica.crm.security.PasswordHasher
import org.athletica.crm.security.UserNotFound
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import org.athletica.crm.storage.sql.EmployeeAccessSql
import org.slf4j.LoggerFactory
import kotlin.time.Clock

/**
 * Вход, регистрация и профиль пользователя в БД. Неверные пароли считаются по логину в `login_failures`
 * по системному времени, как сроки сессий; несуществующий логин проверяется против фиктивного хеша,
 * чтобы время ответа не выдавало, есть ли такой логин.
 */
class DbAuth(
    private val passwordHasher: PasswordHasher,
    private val employees: Employees,
    private val organizations: Organizations,
    private val branches: Branches,
    private val userSettings: UserDisplaySettings,
    private val emailVerifications: EmailVerifications,
    private val sessions: AuthSessions = DbAuthSessions(),
) : Auth {
    /** Хеш, против которого проверяется пароль несуществующего логина. */
    private val dummyHash by lazy { passwordHasher.hash("dummy-password") }

    /** Журнал блокировок входа. */
    private val logger = LoggerFactory.getLogger(DbAuth::class.java)

    context(tr: Transaction)
    override suspend fun login(
        username: String,
        password: String,
        branchId: BranchId,
        lang: Lang,
        clientIp: String?,
    ): AuthenticatedUser {
        val user = verifyCredentials(username, password, branchId, lang)
        context(user.bootstrapContext(lang, clientIp)) {
            if (branches.list().none { it.id == branchId }) {
                throw CommonDomainError("BRANCH_ACCESS_DENIED", "Access to branch denied")
            }
        }
        return user
    }

    context(tr: Transaction)
    override suspend fun availableBranches(
        username: String,
        password: String,
        lang: Lang,
        clientIp: String?,
    ) = context(verifyCredentials(username, password, BranchId.notSelected(), lang).bootstrapContext(lang, clientIp)) {
        branches.list()
    }

    context(tr: Transaction)
    override suspend fun recordFailedLogin(username: String) {
        val now = Clock.System.now()
        tr.sql("DELETE FROM login_failures WHERE last_failed_at <= :since")
            .bind("since", now - LOGIN_LOCK_DURATION)
            .execute()
        val failedCount =
            tr.sql(
                """
                INSERT INTO login_failures (login, failed_count, last_failed_at) VALUES (:login, 1, :now)
                ON CONFLICT (login) DO UPDATE SET failed_count = login_failures.failed_count + 1, last_failed_at = :now
                RETURNING failed_count
                """.trimIndent(),
            )
                .bind("login", username)
                .bind("now", now)
                .firstOrNull { it.asInt("failed_count") }
        if (failedCount == MAX_FAILED_LOGINS) {
            logger.warn("Вход под логином временно заблокирован после $MAX_FAILED_LOGINS неверных паролей")
        }
    }

    context(tr: Transaction)
    override suspend fun userById(id: UserId, branchId: BranchId): AuthenticatedUser =
        tr.sql(
            """
            SELECT u.id, u.login, e.id AS employee_id, e.org_id
            FROM users u
            JOIN employees e ON e.user_id = u.id
            WHERE u.id = :id AND ${EmployeeAccessSql.ACTIVE}
            """.trimIndent(),
        )
            .bind("id", id)
            .firstOrNull { it.toAuthUser(branchId) }
            ?: throw UserNotFound("User with id='$id' not found")

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun switchBranch(branchId: BranchId): AuthenticatedUser {
        ensure(branches.list().any { it.id == branchId }) { CommonDomainError("BRANCH_ACCESS_DENIED", "Access to branch denied") }
        return userById(ctx.userId, branchId)
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun logout() {
        ctx.sessionId?.let { sessions.delete(it, ctx.userId) }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun updateMe(name: NonBlankName, avatarId: UploadId?) {
        avatarId?.let { ensure(uploadInOrg(ctx.orgId, it)) { CommonDomainError("UPLOAD_NOT_FOUND", Messages.UploadNotFound.localize()) } }
        val updatedRows =
            tr.sql("UPDATE employees SET name = :name, avatar_id = :avatarId WHERE user_id = :userId AND org_id = :orgId")
                .bind("name", name.value)
                .bind("avatarId", avatarId)
                .bind("userId", ctx.userId)
                .bind("orgId", ctx.orgId)
                .onViolation("employees_avatar_id_fkey") { CommonDomainError("UPLOAD_NOT_FOUND", Messages.UploadNotFound.localize()) }
                .execute()

        if (updatedRows == 0L) {
            throw UserNotFound("Employee not found for user='${ctx.userId}'")
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun changePassword(oldPassword: String, newPassword: String) {
        // Повторная смена пароля должна проверить хэш, сохранённый предыдущей транзакцией.
        val passwordHash =
            tr.sql("SELECT password_hash FROM users WHERE id = :id FOR UPDATE")
                .bind("id", ctx.userId)
                .firstOrNull { it.asString("password_hash") }
                ?: throw CommonDomainError("USER_NOT_FOUND", "User not found")

        if (!passwordHasher.verify(oldPassword, PasswordHash(passwordHash))) {
            throw CommonDomainError(code = "WRONG_PASSWORD", message = Messages.WrongPassword.localize())
        }

        tr.sql("UPDATE users SET password_hash = :hash WHERE id = :id")
            .bind("hash", passwordHasher.hash(newPassword).value)
            .bind("id", ctx.userId)
            .execute()
        sessions.deleteOthers(ctx.userId, ctx.sessionId)
    }

    /** Регистрирует организацию и владельца, создаёт локализованные настройки по умолчанию. */
    context(tr: Transaction)
    override suspend fun signup(request: SignUp, lang: Lang, clientIp: String?): AuthenticatedUser {
        val validEmail =
            request.login.length <= 254 &&
                request.login.none { it == '\r' || it == '\n' } &&
                runCatching {
                    InternetAddress(request.login, true).also {
                        it.validate()
                        require(it.address == request.login)
                    }
                }.isSuccess
        if (!validEmail) {
            throw CommonDomainError("INVALID_EMAIL", Messages.InvalidRegistrationEmail.localize(lang))
        }
        val orgId = OrgId.new()
        val userId = UserId.new()
        val employeeId = EmployeeId.new()
        val branchId = BranchId.new()
        val hallId = HallId.new()
        tr.sql("INSERT INTO organizations (id, name, timezone, currency) VALUES (:orgId, :orgName, :timezone, :currency)")
            .bind("orgId", orgId)
            .bind("orgName", request.companyName.value)
            .bind("timezone", request.timezone)
            .bind("currency", request.currency.code)
            .onViolation("ck_organizations_timezone") { CommonDomainError("INVALID_TIMEZONE", "Неизвестный часовой пояс") }
            .execute()

        tr.sql("INSERT INTO users (id, login, password_hash) VALUES (:userId, :login, :hash)")
            .bind("userId", userId)
            .bind("login", request.login)
            .bind("hash", passwordHasher.hash(request.password).value)
            .onViolation("users_login_key") { SignUpError.UserAlreadyRegistered() }
            .execute()

        tr.sql("INSERT INTO employees (id, user_id, org_id, name, is_owner) VALUES (:employeeId, :userId, :orgId, :name, true)")
            .bind("employeeId", employeeId)
            .bind("orgId", orgId)
            .bind("userId", userId)
            .bind("name", request.userName.value)
            .execute()

        tr.sql("INSERT INTO branches (id, org_id, name) VALUES (:id, :orgId, :name)")
            .bind("id", branchId)
            .bind("orgId", orgId)
            .bind("name", Messages.DefaultBranchName.localize(lang))
            .execute()

        tr.sql("INSERT INTO halls (id, org_id, branch_id, name) VALUES (:id, :orgId, :branchId, :name)")
            .bind("id", hallId)
            .bind("orgId", orgId)
            .bind("branchId", branchId)
            .bind("name", Messages.DefaultHallName.localize(lang))
            .execute()

        DefaultAttendanceLabels.createFor(orgId, lang)
        DefaultLeadSources.createFor(orgId, lang)
        seedCashArticles(orgId, lang)

        userSettings.new(userId)
        val user = AuthUser(id = userId, orgId = orgId, branchId = branchId, employeeId = employeeId, username = request.login)
        emailVerifications.register(user, request.userName.value, lang)
        return user
    }

    /**
     * Пользователь с логином [username] и паролем [password] в филиале [branchId]. Заблокированный логин
     * отклоняется до проверки пароля; успешный вход обнуляет счётчик неверных паролей.
     */
    context(tr: Transaction)
    private suspend fun verifyCredentials(
        username: String,
        password: String,
        branchId: BranchId,
        lang: Lang,
    ): AuthUser {
        val locked =
            tr.sql("SELECT 1 FROM login_failures WHERE login = :login AND failed_count >= :max AND last_failed_at > :since")
                .bind("login", username)
                .bind("max", MAX_FAILED_LOGINS)
                .bind("since", Clock.System.now() - LOGIN_LOCK_DURATION)
                .firstOrNull { true } != null
        ensure(!locked) { CommonDomainError("LOGIN_TEMPORARILY_LOCKED", Messages.LoginTemporarilyLocked.localize(lang)) }
        val found =
            tr.sql(
                """
                SELECT u.id, u.login, u.password_hash, e.id AS employee_id, e.org_id
                FROM users u
                JOIN employees e ON e.user_id = u.id
                WHERE u.login = :username AND ${EmployeeAccessSql.ACTIVE}
                """.trimIndent(),
            )
                .bind("username", username)
                .firstOrNull { it.toAuthUser(branchId) to PasswordHash(it.asString("password_hash")) }
        val valid = passwordHasher.verify(password, found?.second ?: dummyHash)
        if (found == null || !valid) {
            throw UserNotFound("User with given credentials not found")
        }
        tr.sql("DELETE FROM login_failures WHERE login = :login")
            .bind("login", username)
            .execute()
        return found.first
    }

    context(tr: Transaction)
    private suspend fun AuthUser.bootstrapContext(lang: Lang, clientIp: String?): EmployeeRequestContext {
        val (currency, employee) =
            context(SystemContexts.forOrg(orgId)) {
                organizations.current().currency to employees.byId(employeeId)
            }
        return EmployeeRequestContext(lang, orgId, currency, id, branchId, username, clientIp, employee)
    }
}

private fun Row.toAuthUser(branchId: BranchId) =
    AuthUser(
        id = asUuid("id").toUserId(),
        orgId = asUuid("org_id").toOrgId(),
        branchId = branchId,
        employeeId = asUuid("employee_id").toEmployeeId(),
        username = asString("login"),
    )

private data class AuthUser(
    override val id: UserId,
    override val orgId: OrgId,
    override val branchId: BranchId,
    override val employeeId: EmployeeId,
    override val username: String,
) : AuthenticatedUser

/** Ошибки, возникающие при регистрации нового пользователя. */
sealed class SignUpError(code: String, message: String) : DomainError(code, message) {
    /** Логин уже занят другим пользователем. */
    class UserAlreadyRegistered : SignUpError("USER_ALREADY_REGISTERED", "Пользователь с таким логином уже зарегистрирован")
}
