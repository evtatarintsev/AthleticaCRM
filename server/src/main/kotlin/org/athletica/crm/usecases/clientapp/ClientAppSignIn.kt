package org.athletica.crm.usecases.clientapp

import org.athletica.crm.core.ClientAccountContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientAppSessionId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.SessionRevoked
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.clientapp.auth.CODE_TTL
import org.athletica.crm.domain.clientapp.auth.CallAttempt
import org.athletica.crm.domain.clientapp.auth.CallIssue
import org.athletica.crm.domain.clientapp.auth.ClientAppAccount
import org.athletica.crm.domain.clientapp.auth.ClientAppAccounts
import org.athletica.crm.domain.clientapp.auth.ClientAppCodes
import org.athletica.crm.domain.clientapp.auth.ClientAppSessions
import org.athletica.crm.domain.clientapp.auth.CodeCheck
import org.athletica.crm.domain.clientapp.auth.CodeIssue
import org.athletica.crm.domain.clientapp.auth.CodeOutcome
import org.athletica.crm.domain.clientapp.auth.IssuedClientAppSession
import org.athletica.crm.domain.clientapp.codes.CallCheck
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.domain.clientapp.codes.CodeChannel
import org.athletica.crm.domain.clientapp.codes.VerificationCode
import org.athletica.crm.domain.clientapp.codes.callCheckSupported
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.Transaction
import org.slf4j.LoggerFactory
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant
import kotlin.uuid.Uuid

/**
 * Вход в кабинет клиента кодом в Telegram или звонком: запрос кода и звонка, вход, обновление токена и выход.
 * Подтверждённый звонок оплачивает плательщик из [billing]. [termsVersion] — текущая версия условий;
 * [sessionTtl] — сколько живёт неактивный сеанс.
 */
class ClientAppSignIn(
    private val db: Database,
    private val codes: ClientAppCodes,
    private val accounts: ClientAppAccounts,
    private val sessions: ClientAppSessions,
    private val callCheck: CallCheck,
    private val billing: VerificationBilling,
    private val termsVersion: String,
    private val sessionTtl: Duration,
) {
    private val logger = LoggerFactory.getLogger(ClientAppSignIn::class.java)

    /**
     * Выпускает код на номер [rawPhone] в момент [now] под лимитами частоты. Исход одинаков для любого
     * номера; доставку кода ([VerificationCodeDelivery]) вызывающий запускает после ответа.
     * [lang] — язык ошибки разбора номера.
     */
    suspend fun requestCode(rawPhone: String, lang: Lang, now: Instant): CodeIssue {
        val phone = phone(rawPhone, lang)
        return db.transaction { codes.issue(phone, now) }
    }

    /**
     * Запускает вход звонком на номер [rawPhone] в момент [now]; [ip] — IP человека для провайдера.
     * Попытка заводится и коммитится под лимитами частоты до обращения к провайдеру, поэтому неудачный
     * запуск тоже расходует лимит. Звонок запускается для любого российского номера; номер не из России
     * и ошибка провайдера — `CLIENT_APP_CALL_UNAVAILABLE`, одинаково для любого номера.
     */
    suspend fun requestCall(
        rawPhone: String,
        ip: String?,
        lang: Lang,
        now: Instant,
    ): CallRequest {
        val phone = phone(rawPhone, lang)
        ensure(phone.callCheckSupported) { callUnavailable(lang) }
        val issue =
            when (val issued = db.transaction { codes.issueCall(phone, now) }) {
                is CallIssue.Issued -> issued
                is CallIssue.RateLimited -> return CallRequest.RateLimited(issued.retryAfter)
            }
        return when (val start = callCheck.start(phone, ip)) {
            is CallCheckStart.Started -> {
                db.transaction { codes.callStarted(issue.id, start.checkId) }
                CallRequest.Started(issue.retryAfter, start.callPhone, start.callPhoneHtml, CODE_TTL)
            }
            is CallCheckStart.Failed -> {
                db.transaction { codes.recordOutcome(issue.id, CodeOutcome.PROVIDER_ERROR, start.reason) }
                throw callUnavailable(lang)
            }
        }
    }

    /**
     * Входит по номеру [rawPhone] и коду [rawCode] в момент [now] и открывает сеанс браузера [userAgent]
     * с адреса [ip]; без кода — по последней проверке звонком ([callLogin]). Аккаунт без принятой текущей
     * версии условий входит, только если [acceptedTermsVersion] — текущая версия; иначе верный код или
     * подтверждённый звонок возвращает `CLIENT_APP_TERMS_REQUIRED` без погашения и траты попытки.
     */
    suspend fun login(
        rawPhone: String,
        rawCode: String?,
        acceptedTermsVersion: String?,
        userAgent: String?,
        ip: String?,
        lang: Lang,
        now: Instant,
    ): SignedIn {
        val phone = phone(rawPhone, lang)
        if (rawCode == null) {
            return callLogin(phone, acceptedTermsVersion, userAgent, ip, lang, now)
        }
        val code = VerificationCode.from(rawCode)
        val outcome =
            db.transaction {
                val account = accounts.byPhone(phone)
                val canSignIn = account?.termsVersion == termsVersion || acceptedTermsVersion == termsVersion
                when (codes.check(phone, code, now, consumeAccepted = canSignIn)) {
                    CodeCheck.WRONG -> LoginOutcome.WrongCode
                    CodeCheck.EXPIRED -> LoginOutcome.ExpiredCode
                    CodeCheck.ACCEPTED ->
                        if (canSignIn) {
                            signedIn(phone, account, userAgent, ip, now)
                        } else {
                            LoginOutcome.TermsRequired
                        }
                }
            }
        return outcome.signedIn(lang)
    }

    /**
     * Меняет токен обновления [presentedJti] сеанса [sessionId] аккаунта [accountId] с адреса [ip] в момент [now].
     * Завершённый сеанс или повторно предъявленный токен — [SessionRevoked] (HTTP 401); во втором случае сеанс завершается.
     */
    suspend fun refresh(
        accountId: ClientAppAccountId,
        sessionId: ClientAppSessionId,
        presentedJti: Uuid,
        ip: String?,
        now: Instant,
    ): IssuedClientAppSession = db.transaction { sessions.rotate(sessionId, accountId, presentedJti, ip, now) } ?: throw SessionRevoked()

    /** Завершает все сеансы аккаунта запроса [ctx], кроме сеанса запроса. */
    context(ctx: ClientAccountContext)
    suspend fun terminateOthers() {
        db.transaction { sessions.deleteOthers(ctx.accountId, ctx.sessionId) }
    }

    /** Завершает сеанс запроса [ctx]. */
    context(ctx: ClientAccountContext)
    suspend fun logout() {
        db.transaction { sessions.delete(ctx.sessionId, ctx.accountId) }
    }

    /**
     * Завершает сеанс [sessionId] другого устройства аккаунта запроса: его следующий запрос получит 401.
     * Чужой или уже завершённый сеанс — не ошибка; текущий — `CANNOT_TERMINATE_CURRENT_SESSION` (для него есть выход).
     */
    context(ctx: ClientAccountContext)
    suspend fun terminate(sessionId: ClientAppSessionId) {
        ensure(sessionId != ctx.sessionId) {
            CommonDomainError("CANNOT_TERMINATE_CURRENT_SESSION", Messages.CannotTerminateCurrentSession.localize(ctx.lang))
        }
        db.transaction { sessions.delete(sessionId, ctx.accountId) }
    }

    /**
     * Вход по последней проверке звонком номера [phone]. Статус у провайдера спрашивается вне транзакции и не
     * чаще раза в [STATUS_INTERVAL]; ошибка провайдера — «ждём звонка». Вход и списание выполняются в короткой
     * транзакции под блокировкой строки проверки с её перепроверкой, поэтому параллельные опросы не дадут двух
     * входов. Если у номера есть доступы, но платить некому, вход отклоняется `CLIENT_APP_LOGIN_SUSPENDED`;
     * если доступов нет, человек входит в пустой аккаунт за счёт платформы.
     */
    private suspend fun callLogin(
        phone: PhoneDigits,
        acceptedTermsVersion: String?,
        userAgent: String?,
        ip: String?,
        lang: Lang,
        now: Instant,
    ): SignedIn {
        val call = db.transaction { codes.latestCall(phone) }?.takeIf { it.active(now) } ?: throw codeExpired(lang)
        if (call.confirmedAt == null) {
            confirmed(phone, call, lang, now)
        }
        val outcome =
            db.transaction {
                val locked = codes.lockedCall(call.id)?.takeIf { it.active(now) } ?: return@transaction LoginOutcome.ExpiredCode
                if (locked.confirmedAt == null) {
                    codes.callConfirmed(locked.id, now)
                }
                val account = accounts.byPhone(phone)
                if (account?.termsVersion != termsVersion && acceptedTermsVersion != termsVersion) {
                    return@transaction LoginOutcome.TermsRequired
                }
                val payer = billing.payer(phone)
                if (payer == null && billing.accessible(phone)) {
                    return@transaction LoginOutcome.Suspended
                }
                codes.callUsed(locked.id, now)
                payer?.let { billing.charge(locked.id, it, CodeChannel.CALL) }
                signedIn(phone, account, userAgent, ip, now)
            }
        return outcome.signedIn(lang)
    }

    /**
     * Спрашивает у провайдера, подтверждён ли звонок [call] номера [phone], не чаще раза в [STATUS_INTERVAL].
     * Возвращается, только если подтверждён; иначе записывает момент запроса и отвечает
     * `CLIENT_APP_CALL_PENDING` или, если проверка истекла, `CLIENT_APP_CODE_EXPIRED`.
     */
    private suspend fun confirmed(
        phone: PhoneDigits,
        call: CallAttempt,
        lang: Lang,
        now: Instant,
    ) {
        if (call.statusCheckedAt != null && now - call.statusCheckedAt < STATUS_INTERVAL) {
            throw callPending(lang)
        }
        val status = callCheck.status(checkNotNull(call.checkId))
        if (status == CallCheckStatus.Confirmed) {
            return
        }
        if (status is CallCheckStatus.Failed) {
            logger.warn("Статус звонка входа в кабинет на *{} не получен: {}", phone.value.takeLast(4), status.reason)
        }
        db.transaction { codes.callStatusChecked(call.id, now) }
        throw if (status == CallCheckStatus.Expired) codeExpired(lang) else callPending(lang)
    }

    /** Открывает сеанс номера [phone] с аккаунтом [account] (`null` — новый аккаунт), принимая текущую версию условий. */
    context(tr: Transaction)
    private suspend fun signedIn(
        phone: PhoneDigits,
        account: ClientAppAccount?,
        userAgent: String?,
        ip: String?,
        now: Instant,
    ): LoginOutcome {
        val accountId = account?.id ?: accounts.new(phone, termsVersion, now)
        if (account != null && account.termsVersion != termsVersion) {
            accounts.acceptTerms(accountId, termsVersion, now)
        }
        return LoginOutcome.Success(SignedIn(accountId, sessions.new(accountId, userAgent, ip, now, now - sessionTtl)))
    }

    /** Вход по исходу [this] или ошибка на языке [lang]. */
    private fun LoginOutcome.signedIn(lang: Lang): SignedIn =
        when (this) {
            is LoginOutcome.Success -> signedIn
            LoginOutcome.TermsRequired -> throw CommonDomainError("CLIENT_APP_TERMS_REQUIRED", Messages.ClientAppTermsRequired.localize(lang))
            LoginOutcome.WrongCode -> throw CommonDomainError("CLIENT_APP_CODE_WRONG", Messages.ClientAppCodeWrong.localize(lang))
            LoginOutcome.ExpiredCode -> throw codeExpired(lang)
            LoginOutcome.Suspended -> throw CommonDomainError("CLIENT_APP_LOGIN_SUSPENDED", Messages.ClientAppLoginSuspended.localize(lang))
        }

    /**
     * Номер из [raw]: только цифры и символы оформления, после нормализации 10–15 цифр (E.164);
     * иначе `INVALID_PHONE` на языке [lang].
     */
    private fun phone(raw: String, lang: Lang): PhoneDigits {
        val phone = PhoneDigits.from(raw)?.takeIf { raw.matches(PHONE_CHARS) && it.value.length in PHONE_LENGTH }
        return phone ?: throw CommonDomainError("INVALID_PHONE", Messages.ClientAppInvalidPhone.localize(lang))
    }

    /** Действует ли звонок в момент [now]: запущен, не истёк и не погашен. */
    private fun CallAttempt.active(now: Instant): Boolean = checkId != null && usedAt == null && expiresAt > now

    /** Код или звонок больше не действует. */
    private fun codeExpired(lang: Lang) = CommonDomainError("CLIENT_APP_CODE_EXPIRED", Messages.ClientAppCodeExpired.localize(lang))

    /** Звонка ещё не было. */
    private fun callPending(lang: Lang) = CommonDomainError("CLIENT_APP_CALL_PENDING", Messages.ClientAppCallPending.localize(lang))

    /** Вход звонком недоступен. */
    private fun callUnavailable(lang: Lang) = CommonDomainError("CLIENT_APP_CALL_UNAVAILABLE", Messages.ClientAppCallUnavailable.localize(lang))

    private companion object {
        /** Чаще этого статус звонка у провайдера не спрашивается. */
        val STATUS_INTERVAL = 2.seconds

        /** Допустимые символы номера на входе: цифры и оформление. */
        val PHONE_CHARS = Regex("[0-9+()\\- ]+")

        /** Допустимое число цифр номера по E.164. */
        val PHONE_LENGTH = 10..15
    }
}

/** Исход запроса звонка. */
sealed interface CallRequest {
    /** Через сколько можно запросить следующий код или звонок. */
    val retryAfter: Duration

    /** Звонок запущен: звонить на [callPhone] ([callPhoneHtml] — ссылкой от провайдера) в течение [expiresIn]. */
    data class Started(
        override val retryAfter: Duration,
        val callPhone: String,
        val callPhoneHtml: String?,
        val expiresIn: Duration,
    ) : CallRequest

    /** Лимит частоты: звонок не запускался. */
    data class RateLimited(override val retryAfter: Duration) : CallRequest
}

/** Исход входа, зафиксированный транзакцией: потраченная попытка и подтверждение звонка сохраняются и при ошибке. */
private sealed interface LoginOutcome {
    /** Нужно принять текущую версию условий. */
    data object TermsRequired : LoginOutcome

    /** Код неверный. */
    data object WrongCode : LoginOutcome

    /** Код или звонок больше не действует. */
    data object ExpiredCode : LoginOutcome

    /** Звонок подтверждён, у номера есть доступы, но все их организации в долгу до порога. */
    data object Suspended : LoginOutcome

    /** Вход выполнен: [signedIn]. */
    data class Success(val signedIn: SignedIn) : LoginOutcome
}

/** Успешный вход: аккаунт [accountId] и его новый сеанс [session]. */
data class SignedIn(
    val accountId: ClientAppAccountId,
    val session: IssuedClientAppSession,
)
