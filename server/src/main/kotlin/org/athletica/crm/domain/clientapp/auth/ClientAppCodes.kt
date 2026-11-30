package org.athletica.crm.domain.clientapp.auth

import arrow.core.raise.context.Raise
import io.r2dbc.spi.Row
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.auth.oneTimeTokenHash
import org.athletica.crm.domain.clientapp.codes.CodeChannel
import org.athletica.crm.domain.clientapp.codes.VerificationCode
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asInstantOrNull
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asStringOrNull
import org.athletica.crm.storage.asUuid
import kotlin.time.Duration
import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant
import kotlin.uuid.Uuid

/**
 * Попытки подтверждения входа в кабинет: коды в Telegram и звонки. Строка пишется на каждый запуск, для любого
 * номера: по строкам считаются лимиты частоты, общие для кодов и звонков, поэтому посторонний номер ограничен
 * так же, как приглашённый.
 */
interface ClientAppCodes {
    /** Выпускает код в Telegram на [phone] в момент [now], если лимиты частоты позволяют. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun issue(phone: PhoneDigits, now: Instant): CodeIssue

    /** Заводит попытку входа звонком на [phone] в момент [now], если лимиты частоты позволяют; звонок запускает вызывающий. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun issueCall(phone: PhoneDigits, now: Instant): CallIssue

    /**
     * Проверяет [code] против последнего кода номера [phone] в момент [now]. Неверный код тратит
     * попытку, верный гасит код только при [consumeAccepted]: транзакцию надо зафиксировать при любом исходе.
     * До принятия условий верный код проверяется без погашения.
     */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun check(
        phone: PhoneDigits,
        code: VerificationCode,
        now: Instant,
        consumeAccepted: Boolean = true,
    ): CodeCheck

    /** Записывает исход отправки [outcome] попытки [id]; [reason] — причина ошибки провайдера. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun recordOutcome(id: Uuid, outcome: CodeOutcome, reason: String? = null)

    /** Запоминает, что звонок попытки [id] запущен проверкой [checkId] провайдера: исход «отправлено». */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun callStarted(id: Uuid, checkId: String)

    /** Последняя попытка входа звонком номера [phone] без блокировки; `null` — звонков не было. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun latestCall(phone: PhoneDigits): CallAttempt?

    /** Попытка входа звонком [id] под блокировкой строки до конца транзакции. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun lockedCall(id: Uuid): CallAttempt?

    /** Запоминает момент [now] последнего запроса статуса звонка [id] у провайдера. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun callStatusChecked(id: Uuid, now: Instant)

    /** Запоминает, что звонок [id] подтверждён провайдером в момент [now]. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun callConfirmed(id: Uuid, now: Instant)

    /** Гасит звонок [id]: по нему выполнен вход в момент [now]. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun callUsed(id: Uuid, now: Instant)
}

/** Исход отправки кода или запуска звонка, как он хранится в `client_app_codes.outcome`. */
enum class CodeOutcome {
    /** Отправка ещё не завершилась. */
    PENDING,

    /** Код отправлен или звонок запущен. */
    SENT,

    /** Платить некому: код не отправлялся. */
    NO_PAYER,

    /** На номер доставить нельзя. */
    UNDELIVERABLE,

    /** Провайдер ответил ошибкой или не ответил. */
    PROVIDER_ERROR,
}

/** Исход выпуска кода. */
sealed interface CodeIssue {
    /** Через сколько можно запросить следующий код. */
    val retryAfter: Duration

    /** Код [code] выпущен, его строка — [id]. */
    data class Issued(val id: Uuid, val code: VerificationCode, override val retryAfter: Duration) : CodeIssue

    /** Лимит частоты: код не выпущен. */
    data class RateLimited(override val retryAfter: Duration) : CodeIssue
}

/** Исход заведения попытки входа звонком. */
sealed interface CallIssue {
    /** Через сколько можно запросить следующий код или звонок. */
    val retryAfter: Duration

    /** Попытка заведена, её строка — [id]. */
    data class Issued(val id: Uuid, override val retryAfter: Duration) : CallIssue

    /** Лимит частоты: звонок не запускается. */
    data class RateLimited(override val retryAfter: Duration) : CallIssue
}

/** Попытка входа звонком. */
data class CallAttempt(
    /** Идентификатор строки. */
    val id: Uuid,
    /** Идентификатор проверки провайдера; `null` — звонок не запустился. */
    val checkId: String?,
    /** Момент, после которого проверка не действует. */
    val expiresAt: Instant,
    /** Момент входа по звонку; `null` — вход не выполнялся. */
    val usedAt: Instant?,
    /** Момент подтверждения звонка провайдером; `null` — звонка ещё не было. */
    val confirmedAt: Instant?,
    /** Момент последнего запроса статуса у провайдера; `null` — не запрашивался. */
    val statusCheckedAt: Instant?,
)

/** Исход проверки кода. */
enum class CodeCheck {
    /** Код верный; погашен, если проверка запрашивала погашение. */
    ACCEPTED,

    /** Код неверный, попытка засчитана. */
    WRONG,

    /** Кода нет, он истёк, погашен или попытки кончились — нужен новый код. */
    EXPIRED,
}

/** Хэш кода [code] строки [id], как он хранится в `client_app_codes.code_hash`: SHA-256 от `id` и кода подряд. */
fun codeHash(id: Uuid, code: VerificationCode): String = oneTimeTokenHash("$id${code.value}")

/**
 * Момент, с которого номеру можно выпустить следующий код, по моментам выпуска [issuedDesc]
 * за последние сутки (от нового к старому): 60 с после последнего, не больше 5 в час и 10 в сутки.
 * `null` — ограничений нет.
 */
fun nextCodeAllowedAt(issuedDesc: List<Instant>): Instant? =
    listOfNotNull(
        issuedDesc.firstOrNull()?.plus(CODE_INTERVAL),
        issuedDesc.getOrNull(CODES_PER_HOUR - 1)?.plus(1.hours),
        issuedDesc.getOrNull(CODES_PER_DAY - 1)?.plus(1.days),
    ).maxOrNull()

/** Реализация [ClientAppCodes] поверх таблицы `client_app_codes`. */
class DbClientAppCodes : ClientAppCodes {
    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun issue(phone: PhoneDigits, now: Instant): CodeIssue {
        val code = VerificationCode.random()
        return when (val issued = attempt(phone, now, CodeChannel.TELEGRAM) { codeHash(it, code) }) {
            is CallIssue.Issued -> CodeIssue.Issued(issued.id, code, issued.retryAfter)
            is CallIssue.RateLimited -> CodeIssue.RateLimited(issued.retryAfter)
        }
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun issueCall(phone: PhoneDigits, now: Instant): CallIssue = attempt(phone, now, CodeChannel.CALL) { null }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun check(
        phone: PhoneDigits,
        code: VerificationCode,
        now: Instant,
        consumeAccepted: Boolean,
    ): CodeCheck {
        val latest =
            tr.sql(
                """
                SELECT id, code_hash, expires_at, attempts, used_at FROM client_app_codes
                WHERE phone_digits = :phone AND code_hash IS NOT NULL
                ORDER BY created_at DESC, id DESC LIMIT 1 FOR UPDATE
                """.trimIndent(),
            )
                .bind("phone", phone.value)
                .firstOrNull { row -> LatestCode(row.asUuid("id"), row.asString("code_hash"), row.asInstant("expires_at"), row.asInt("attempts"), row.asInstantOrNull("used_at")) }
        if (latest == null || latest.usedAt != null || latest.expiresAt <= now || latest.attempts >= MAX_ATTEMPTS) {
            return CodeCheck.EXPIRED
        }
        if (latest.hash != codeHash(latest.id, code)) {
            tr.sql("UPDATE client_app_codes SET attempts = attempts + 1 WHERE id = :id").bind("id", latest.id).execute()
            return CodeCheck.WRONG
        }
        if (consumeAccepted) {
            tr.sql("UPDATE client_app_codes SET used_at = :now WHERE id = :id").bind("id", latest.id).bind("now", now).execute()
        }
        return CodeCheck.ACCEPTED
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun recordOutcome(id: Uuid, outcome: CodeOutcome, reason: String?) {
        tr.sql("UPDATE client_app_codes SET outcome = :outcome, failure_reason = :reason WHERE id = :id")
            .bind("id", id).bind("outcome", outcome.name).bind("reason", reason).execute()
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun callStarted(id: Uuid, checkId: String) {
        tr.sql("UPDATE client_app_codes SET outcome = 'SENT', check_id = :checkId WHERE id = :id").bind("id", id).bind("checkId", checkId).execute()
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun latestCall(phone: PhoneDigits): CallAttempt? =
        tr.sql("SELECT $CALL_COLUMNS FROM client_app_codes WHERE phone_digits = :phone AND channel = 'CALL' ORDER BY created_at DESC, id DESC LIMIT 1")
            .bind("phone", phone.value)
            .firstOrNull { it.callAttempt() }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun lockedCall(id: Uuid): CallAttempt? =
        tr.sql("SELECT $CALL_COLUMNS FROM client_app_codes WHERE id = :id AND channel = 'CALL' FOR UPDATE")
            .bind("id", id)
            .firstOrNull { it.callAttempt() }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun callStatusChecked(id: Uuid, now: Instant) {
        tr.sql("UPDATE client_app_codes SET status_checked_at = :now WHERE id = :id").bind("id", id).bind("now", now).execute()
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun callConfirmed(id: Uuid, now: Instant) {
        tr.sql("UPDATE client_app_codes SET confirmed_at = :now, status_checked_at = :now WHERE id = :id AND confirmed_at IS NULL")
            .bind("id", id).bind("now", now).execute()
    }

    context(tr: Transaction, raise: Raise<AppError>)
    override suspend fun callUsed(id: Uuid, now: Instant) {
        tr.sql("UPDATE client_app_codes SET used_at = :now WHERE id = :id").bind("id", id).bind("now", now).execute()
    }

    /**
     * Заводит попытку способа [channel] на [phone] в момент [now] под лимитами частоты, общими для всех способов;
     * [hash] даёт хэш кода по идентификатору строки (`null` — у способа нет кода). Попытки одного номера
     * сериализуются `pg_advisory_xact_lock`.
     */
    context(tr: Transaction, raise: Raise<AppError>)
    private suspend fun attempt(
        phone: PhoneDigits,
        now: Instant,
        channel: CodeChannel,
        hash: (Uuid) -> String?,
    ): CallIssue {
        tr.sql("SELECT pg_advisory_xact_lock(hashtext(:phone))").bind("phone", phone.value).firstOrNull { true }
        val issued = issuedSince(phone, now - 1.days)
        val allowedAt = nextCodeAllowedAt(issued)
        if (allowedAt != null && allowedAt > now) {
            return CallIssue.RateLimited(allowedAt - now)
        }
        val id = Uuid.generateV7()
        tr.sql(
            """
            INSERT INTO client_app_codes (id, phone_digits, code_hash, created_at, expires_at, channel, outcome)
            VALUES (:id, :phone, :hash, :now, :expiresAt, :channel, 'PENDING')
            """.trimIndent(),
        )
            .bind("id", id)
            .bind("phone", phone.value)
            .bind("hash", hash(id))
            .bind("now", now)
            .bind("expiresAt", now + CODE_TTL)
            .bind("channel", channel.name)
            .execute()
        val retryAt = checkNotNull(nextCodeAllowedAt(listOf(now) + issued))
        return CallIssue.Issued(id, retryAt - now)
    }

    /** Моменты попыток номера [phone] после [since], от новой к старой. */
    context(tr: Transaction, raise: Raise<AppError>)
    private suspend fun issuedSince(phone: PhoneDigits, since: Instant): List<Instant> =
        tr.sql(
            """
            SELECT created_at FROM client_app_codes
            WHERE phone_digits = :phone AND created_at > :since
            ORDER BY created_at DESC LIMIT $CODES_PER_DAY
            """.trimIndent(),
        )
            .bind("phone", phone.value)
            .bind("since", since)
            .list { it.asInstant("created_at") }

    /** Попытка входа звонком из строки с колонками [CALL_COLUMNS]. */
    private fun Row.callAttempt(): CallAttempt =
        CallAttempt(
            asUuid("id"),
            asStringOrNull("check_id"),
            asInstant("expires_at"),
            asInstantOrNull("used_at"),
            asInstantOrNull("confirmed_at"),
            asInstantOrNull("status_checked_at"),
        )

    /** Последний код номера. */
    private data class LatestCode(
        /** Идентификатор строки кода. */
        val id: Uuid,
        /** Хэш кода ([codeHash]). */
        val hash: String,
        /** Момент, после которого код не действует. */
        val expiresAt: Instant,
        /** Потраченные неверные попытки. */
        val attempts: Int,
        /** Момент входа по коду; `null` — код не использован. */
        val usedAt: Instant?,
    )

    private companion object {
        /** Колонки попытки входа звонком. */
        const val CALL_COLUMNS = "id, check_id, expires_at, used_at, confirmed_at, status_checked_at"
    }
}

/** Срок действия кода и проверки звонком. */
val CODE_TTL = 5.minutes

/** Минимальный промежуток между кодами на номер. */
private val CODE_INTERVAL = 60.seconds

/** Не больше стольких кодов на номер за час. */
private const val CODES_PER_HOUR = 5

/** Не больше стольких кодов на номер за сутки. */
private const val CODES_PER_DAY = 10

/** Столько неверных попыток гасят код. */
private const val MAX_ATTEMPTS = 5
