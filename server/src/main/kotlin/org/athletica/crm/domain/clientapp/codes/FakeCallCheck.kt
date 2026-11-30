package org.athletica.crm.domain.clientapp.codes

import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.slf4j.LoggerFactory
import kotlin.time.Clock
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant
import kotlin.uuid.Uuid

/**
 * Подделка входа звонком для локальной разработки и стенда e2e (`CLIENT_APP_FAKE_CALL_CHECK=true`):
 * выдаёт номер [CALL_PHONE] и подтверждает проверку при первом запросе статуса через 3 с после запуска.
 * Подтверждает любой номер, поэтому при создании пишет предупреждение в журнал. Момент запуска хранится
 * в идентификаторе проверки: подделке не нужно состояние, и она переживает перезапуск сервера.
 */
class FakeCallCheck(private val clock: Clock = Clock.System) : CallCheck {
    init {
        LoggerFactory.getLogger(FakeCallCheck::class.java).warn("Вход звонком в кабинет не проверяет номер: включена подделка CLIENT_APP_FAKE_CALL_CHECK")
    }

    override suspend fun start(phone: PhoneDigits, ip: String?): CallCheckStart = CallCheckStart.Started("$PREFIX${clock.now().toEpochMilliseconds()}-${Uuid.random()}", CALL_PHONE, null)

    override suspend fun status(checkId: String): CallCheckStatus {
        val startedAt =
            checkId.removePrefix(PREFIX).substringBefore('-').toLongOrNull()?.let { Instant.fromEpochMilliseconds(it) }
                ?: return CallCheckStatus.Failed("UNKNOWN_CHECK")
        return if (clock.now() - startedAt >= CONFIRM_AFTER) {
            CallCheckStatus.Confirmed
        } else {
            CallCheckStatus.Pending
        }
    }

    companion object {
        /** Номер «для звонка», который выдаёт подделка. */
        const val CALL_PHONE = "70000000000"

        /** Префикс идентификатора проверки подделки. */
        private const val PREFIX = "fake-"

        /** Через сколько после запуска проверка считается подтверждённой. */
        private val CONFIRM_AFTER = 3.seconds
    }
}
