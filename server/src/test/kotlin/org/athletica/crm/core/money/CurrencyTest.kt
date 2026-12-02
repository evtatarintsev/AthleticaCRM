package org.athletica.crm.core.money

import kotlinx.serialization.SerializationException
import org.athletica.crm.api.appJson
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class CurrencyTest {
    @Test
    fun `from принимает поддерживаемые валюты`() {
        Currency.entries.forEach { assertEquals(it, Currency.from(it.code)) }
    }

    @Test
    fun `from не зависит от регистра`() {
        assertEquals(Currency.RUB, Currency.from("rub"))
    }

    @Test
    fun `from отвергает неизвестный код`() {
        assertEquals("UNKNOWN_CURRENCY", assertFailsWith<CommonDomainError> { Currency.from("XXX") }.code)
    }

    @Test
    fun `from отвергает пустую строку`() {
        assertFailsWith<CommonDomainError> { Currency.from("") }
    }

    @Test
    fun `String toCurrency эквивалентен Currency from`() {
        assertEquals(Currency.from("RUB"), "RUB".toCurrency())
    }

    @Test
    fun `сериализуется как ISO-код`() {
        val encoded = appJson.encodeToString(Currency.serializer(), Currency.USD)
        assertEquals("\"USD\"", encoded)
    }

    @Test
    fun `десериализует валидный код`() {
        val decoded = appJson.decodeFromString(Currency.serializer(), "\"EUR\"")
        assertEquals(Currency.EUR, decoded)
    }

    @Test
    fun `десериализация неизвестного кода бросает SerializationException`() {
        assertFailsWith<SerializationException> {
            appJson.decodeFromString(Currency.serializer(), "\"XXX\"")
        }
    }
}
