package org.athletica.crm.usecases.clients.import

import kotlinx.datetime.LocalDate
import org.athletica.crm.core.Gender
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ValueParsersTest {
    @Test
    fun `parseName trim и проверка непустоты`() {
        assertEquals("Иванов И", (ValueParsers.parseName("  Иванов И  ") as Parsed.Ok).value.value)
        assertTrue(ValueParsers.parseName("   ") is Parsed.Invalid)
        assertTrue(ValueParsers.parseName("") is Parsed.Invalid)
        assertTrue(ValueParsers.parseName(null) is Parsed.Invalid)
    }

    @Test
    fun `parseDate пустая строка → null`() {
        assertNull((ValueParsers.parseDate("", null) as Parsed.Ok).value)
        assertNull((ValueParsers.parseDate("   ", null) as Parsed.Ok).value)
        assertNull((ValueParsers.parseDate(null, null) as Parsed.Ok).value)
    }

    @Test
    fun `parseDate распознаёт распространённые форматы`() {
        val expected = LocalDate(2019, 11, 15)
        assertEquals(expected, (ValueParsers.parseDate("15.11.2019", null) as Parsed.Ok).value)
        assertEquals(expected, (ValueParsers.parseDate("2019-11-15", null) as Parsed.Ok).value)
        assertEquals(expected, (ValueParsers.parseDate("15/11/2019", null) as Parsed.Ok).value)
        assertEquals(expected, (ValueParsers.parseDate("15-11-2019", null) as Parsed.Ok).value)
    }

    @Test
    fun `parseDate использует кастомный pattern если задан`() {
        val expected = LocalDate(2019, 11, 15)
        assertEquals(expected, (ValueParsers.parseDate("11/15/2019", "MM/dd/yyyy") as Parsed.Ok).value)
    }

    @Test
    fun `parseDate возвращает ошибку при невалидной дате`() {
        assertIs<Parsed.Invalid>(ValueParsers.parseDate("не дата", null))
        assertIs<Parsed.Invalid>(ValueParsers.parseDate("11/15/2019", "dd.MM.yyyy"))
    }

    @Test
    fun `parseDate не подменяет несуществующий день последним днём месяца`() {
        assertIs<Parsed.Invalid>(ValueParsers.parseDate("31.02.2011", "dd.MM.yyyy"))
        assertIs<Parsed.Invalid>(ValueParsers.parseDate("29.02.2023", null))
        assertEquals(LocalDate(2024, 2, 29), (ValueParsers.parseDate("29.02.2024", null) as Parsed.Ok).value)
    }

    @Test
    fun `parseDecimal с разными форматами`() {
        assertEquals(3056.0, (ValueParsers.parseDecimal("3056.00") as Parsed.Ok).value)
        assertEquals(3056.5, (ValueParsers.parseDecimal("3056,50") as Parsed.Ok).value)
        assertEquals(1234.5, (ValueParsers.parseDecimal("1 234,5") as Parsed.Ok).value)
        assertEquals(-266.0, (ValueParsers.parseDecimal("-266.00") as Parsed.Ok).value)
    }

    @Test
    fun `parseDecimal пусто → null, нечисло → ошибка`() {
        assertNull((ValueParsers.parseDecimal("") as Parsed.Ok).value)
        assertNull((ValueParsers.parseDecimal(null) as Parsed.Ok).value)
        assertIs<Parsed.Invalid>(ValueParsers.parseDecimal("abc"))
    }

    @Test
    fun `parseGender пусто → null без обращения к маппингу`() {
        assertNull((ValueParsers.parseGender("", emptyMap()) as Parsed.Ok).value)
        assertNull((ValueParsers.parseGender(null, emptyMap()) as Parsed.Ok).value)
        assertNull((ValueParsers.parseGender("   ", emptyMap()) as Parsed.Ok).value)
    }

    @Test
    fun `parseGender возвращает Gender из пользовательского маппинга`() {
        val mapping = mapOf("Мужской" to Gender.MALE, "Женский" to Gender.FEMALE)
        assertEquals(Gender.MALE, (ValueParsers.parseGender("Мужской", mapping) as Parsed.Ok).value)
        assertEquals(Gender.FEMALE, (ValueParsers.parseGender(" Женский ", mapping) as Parsed.Ok).value)
    }

    @Test
    fun `parseGender ошибка если значение не покрыто маппингом`() {
        assertIs<Parsed.Invalid>(ValueParsers.parseGender("男", mapOf("Мужской" to Gender.MALE)))
    }

    @Test
    fun `parseMoney сохраняет копейки точно`() {
        fun rub(raw: String) = (ValueParsers.parseMoney(raw, Currency.RUB) as Parsed.Ok).value
        assertEquals(Money(115, Currency.RUB), rub("1.15"))
        assertEquals(Money(29, Currency.RUB), rub("0,29"))
        assertEquals(Money(-1050, Currency.RUB), rub("-10,5"))
        assertEquals(Money(120_050, Currency.RUB), rub("1 200,50"))
        assertEquals(Money(120_050, Currency.RUB), rub("1\u00A0200,50"))
        assertEquals(Money(30_000, Currency.RUB), rub("+300"))
    }

    @Test
    fun `parseMoney пусто → null, лишние знаки и нечисло → ошибка`() {
        assertNull((ValueParsers.parseMoney("  ", Currency.RUB) as Parsed.Ok).value)
        assertNull((ValueParsers.parseMoney(null, Currency.RUB) as Parsed.Ok).value)
        assertIs<Parsed.Invalid>(ValueParsers.parseMoney("1,005", Currency.RUB))
        assertIs<Parsed.Invalid>(ValueParsers.parseMoney("abc", Currency.RUB))
        assertIs<Parsed.Invalid>(ValueParsers.parseMoney("-", Currency.RUB))
        assertIs<Parsed.Invalid>(ValueParsers.parseMoney("1.2.3", Currency.RUB))
        assertIs<Parsed.Invalid>(ValueParsers.parseMoney("99999999999999999999", Currency.RUB))
    }
}
