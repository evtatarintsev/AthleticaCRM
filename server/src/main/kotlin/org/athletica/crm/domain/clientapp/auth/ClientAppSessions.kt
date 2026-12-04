package org.athletica.crm.domain.clientapp.auth

import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientAppSessionId
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant
import kotlin.uuid.Uuid

/**
 * Сеансы аккаунтов кабинета — браузеры и устройства. Правила те же, что у сеансов сотрудников
 * (`AuthSessions`): токены принимаются, пока существует запись сеанса; завершение — удаление записи.
 */
interface ClientAppSessions {
    /**
     * Открывает сеанс аккаунта [accountId] из браузера или приложения с заголовком [userAgent] и адреса [ip] в момент [now].
     * Заодно удаляет сеансы аккаунта без активности с момента [staleBefore].
     */
    context(tr: Transaction)
    suspend fun new(
        accountId: ClientAppAccountId,
        userAgent: String?,
        ip: String?,
        now: Instant,
        staleBefore: Instant,
    ): IssuedClientAppSession

    /**
     * Меняет токен обновления сеанса [id] аккаунта [accountId] по предъявленному [presentedJti] в момент [now];
     * известный [ip] запоминается как адрес последнего обращения.
     * Повтор с предыдущим токеном в окне гонки возвращает текущий без новой ротации.
     * `null` — сеанса нет, аккаунт удалён или токен заменён раньше окна гонки; в последнем случае сеанс удаляется,
     * поэтому транзакцию вызывающего надо зафиксировать.
     */
    context(tr: Transaction)
    suspend fun rotate(
        id: ClientAppSessionId,
        accountId: ClientAppAccountId,
        presentedJti: Uuid,
        ip: String?,
        now: Instant,
    ): IssuedClientAppSession?

    /** Существует ли сеанс [id] аккаунта [accountId] и не удалён ли сам аккаунт. */
    context(tr: Transaction)
    suspend fun isActive(id: ClientAppSessionId, accountId: ClientAppAccountId): Boolean

    /** Завершает сеанс [id] аккаунта [accountId]; отсутствующий сеанс — не ошибка. */
    context(tr: Transaction)
    suspend fun delete(id: ClientAppSessionId, accountId: ClientAppAccountId)

    /** Завершает все сеансы аккаунта [accountId], кроме сеанса [keep]. */
    context(tr: Transaction)
    suspend fun deleteOthers(accountId: ClientAppAccountId, keep: ClientAppSessionId)

    /** Завершает все сеансы аккаунта [accountId]. */
    context(tr: Transaction)
    suspend fun deleteAll(accountId: ClientAppAccountId)
}

/** Сеанс с действующим токеном обновления. */
data class IssuedClientAppSession(
    /** Идентификатор сеанса — claim `sid` обоих токенов. */
    val id: ClientAppSessionId,
    /** Идентификатор действующего токена обновления — claim `jti`. */
    val refreshJti: Uuid,
)
