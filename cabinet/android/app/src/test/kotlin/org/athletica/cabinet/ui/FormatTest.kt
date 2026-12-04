package org.athletica.cabinet.ui

import org.athletica.cabinet.api.generated.Currency
import org.athletica.cabinet.api.generated.Money
import java.time.ZoneOffset
import java.util.Locale
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant

/** Повторяет `ui/money.test.ts` и `ui/ago.test.ts` веба. */
class FormatTest {
    private val ru = Locale.forLanguageTag("ru")

    @Test
    fun `рубли с копейками и знаком`() {
        assertEquals("+500,00 ₽", formatMoney(Money(50_000, Currency.RUB), ru, signed = true))
        assertEquals("-1 200,50 ₽", formatMoney(Money(-120_050, Currency.RUB), ru))
    }

    private val now = Instant.parse("2026-11-20T12:00:00Z")

    /** «Сколько прошло» для момента на [seconds] секунд раньше [now]. */
    private fun before(seconds: Long) = ago(now - seconds.seconds, now, ru, ZoneOffset.UTC)

    @Test
    fun `недавнее — относительным временем`() {
        assertEquals("сейчас", before(10))
        assertEquals("2 минуты назад", before(120))
        assertEquals("6 часов назад", before(6 * 3_600))
        assertEquals("вчера", before(86_400))
    }

    /** Пробел перед «г.» зависит от данных локали платформы (обычный, U+00A0 или U+202F) и не проверяется. */
    @Test
    fun `старше недели — дата`() {
        assertEquals("12 нояб. 2026 г.", before(8 * 86_400).replace(Regex("[\u00A0\u202F]"), " "))
    }

    @Test
    fun `шаблоны дат экранов`() {
        val date = kotlinx.datetime.LocalDate(2026, 11, 20)
        val en = Locale.ENGLISH

        assertEquals("20 ноября", dayMonth(date, ru))
        assertEquals("November 20, 2026", fullDate(date, en))
        assertEquals("ноябрь 2026", formatDate(date, "LLLL yyyy", ru))
        assertEquals("пятница", formatDate(date, "EEEE", ru))
        assertEquals("Fri", formatDate(date, "EEE", en))
    }
}
