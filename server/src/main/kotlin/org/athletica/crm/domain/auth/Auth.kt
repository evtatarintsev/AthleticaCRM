package org.athletica.crm.domain.auth

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.auth.AuthenticatedUser
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.branch.Branch
import org.athletica.crm.storage.Transaction
import kotlin.time.Duration.Companion.minutes

interface Auth {
    context(tr: Transaction)
    suspend fun login(
        username: String,
        password: String,
        branchId: BranchId,
        lang: Lang,
        clientIp: String?,
    ): AuthenticatedUser

    /**
     * Засчитывает неверный пароль для логина [username]; заодно удаляет неудачи старше срока блокировки.
     * После [MAX_FAILED_LOGINS] неудач подряд вход под логином отклоняется на [LOGIN_LOCK_DURATION].
     */
    context(tr: Transaction)
    suspend fun recordFailedLogin(username: String)

    context(tr: Transaction)
    suspend fun signup(request: SignUp, lang: Lang, clientIp: String?): AuthenticatedUser

    /** Завершает сессию, в которой выполнен запрос. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun logout()

    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun updateMe(name: NonBlankName, avatarId: UploadId?)

    /** Меняет пароль [oldPassword] на [newPassword] и завершает все другие сессии пользователя. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun changePassword(oldPassword: String, newPassword: String)

    context(tr: Transaction)
    suspend fun availableBranches(
        username: String,
        password: String,
        lang: Lang,
        clientIp: String?,
    ): List<Branch>

    context(tr: Transaction)
    suspend fun userById(id: UserId, branchId: BranchId): AuthenticatedUser

    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun switchBranch(branchId: BranchId): AuthenticatedUser
}

/** Число неверных паролей подряд, после которого вход под логином временно отклоняется. */
const val MAX_FAILED_LOGINS = 10

/** Срок блокировки входа, отсчитываемый от последней неверной попытки. */
val LOGIN_LOCK_DURATION = 15.minutes

/** Данные регистрации новой организации и её владельца. */
data class SignUp(
    /** Название организации. */
    val companyName: NonBlankName,
    /** Имя владельца. */
    val userName: NonBlankName,
    /** Логин владельца — адрес электронной почты. */
    val login: String,
    /** Пароль владельца в открытом виде. */
    val password: String,
    /** Часовой пояс организации. */
    val timezone: String,
    /** Валюта организации; фиксируется на регистрации. */
    val currency: Currency,
)
