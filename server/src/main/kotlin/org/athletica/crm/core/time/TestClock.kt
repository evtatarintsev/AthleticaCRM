package org.athletica.crm.core.time

import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import kotlin.time.Clock
import kotlin.time.Duration
import kotlin.time.Instant

/**
 * Бизнес-часы стенда e2e (`Di.clock` при заданном токене тестовых хуков): системное время со сдвигом.
 * [set] переводит часы на момент не раньше текущего, дальше время идёт от него; часы общие на процесс.
 */
class TestClock : Clock {
    /** Сдвиг от системного времени; только растёт. */
    @Volatile
    private var offset: Duration = Duration.ZERO

    override fun now(): Instant = Clock.System.now() + offset

    /** Переводит часы на момент [target]; момент раньше текущего — ошибка `TEST_CLOCK_BACKWARDS`. */
    @Synchronized
    fun set(target: Instant) {
        val system = Clock.System.now()
        ensure(target >= system + offset) {
            CommonDomainError("TEST_CLOCK_BACKWARDS", "Время стенда идёт только вперёд: $target раньше ${system + offset}")
        }
        offset = target - system
    }
}
