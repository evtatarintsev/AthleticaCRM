package org.athletica.crm.domain.clientapp.codes

import kotlinx.coroutines.test.runTest
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant

/** Тесты подделки входа звонком [FakeCallCheck] и правила региона [callCheckSupported]. */
class FakeCallCheckTest {
    private var now = Instant.parse("2026-11-30T10:00:00Z")
    private val clock =
        object : Clock {
            override fun now(): Instant = now
        }

    @Test
    fun `подтверждает проверку через 3 секунды после запуска`() =
        runTest {
            val check = FakeCallCheck(clock)
            val started = assertIs<CallCheckStart.Started>(check.start(PhoneDigits.from("+79991234567") ?: error("номер"), null))

            assertEquals(FakeCallCheck.CALL_PHONE, started.callPhone)
            now += 2.seconds
            assertEquals(CallCheckStatus.Pending, check.status(started.checkId))
            now += 1.seconds
            assertEquals(CallCheckStatus.Confirmed, check.status(started.checkId))
            assertEquals(CallCheckStatus.Confirmed, FakeCallCheck(clock).status(started.checkId))
        }

    @Test
    fun `российские номера — да, +76 +77 и другие страны — нет`() {
        assertTrue(digits("+7 999 123-45-67").callCheckSupported)
        assertTrue(digits("8 903 123-45-67").callCheckSupported)
        assertFalse(digits("+7 701 123-45-67").callCheckSupported)
        assertFalse(digits("+7 600 123-45-67").callCheckSupported)
        assertFalse(digits("+375 29 123-45-67").callCheckSupported)
    }

    private fun digits(raw: String) = PhoneDigits.from(raw) ?: error("номер")
}
