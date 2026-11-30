package org.athletica.crm.domain.telegramgateway

import org.athletica.crm.core.errors.DomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Тесты границ кода [GatewayCode] и срока [GatewayCodeTtl]. */
class GatewayCodeTest {
    private fun code(value: String): GatewayCode = GatewayCode.from(value)

    private fun ttl(seconds: Int): GatewayCodeTtl = GatewayCodeTtl.from(seconds)

    @Test
    fun `код из 4 и 8 цифр допустим`() {
        assertEquals("1234", code("1234").value)
        assertEquals("12345678", code("12345678").value)
    }

    @Test
    fun `код короче 4, длиннее 8 или с нецифровыми символами отклоняется`() {
        listOf("123", "123456789", "12a4", "12 34", "١٢٣٤", "").forEach {
            assertEquals("INVALID_GATEWAY_CODE", assertFailsWith<DomainError> { code(it) }.code, it)
        }
    }

    @Test
    fun `код не попадает в строковое представление`() {
        assertEquals("GatewayCode(***)", code("482915").toString())
    }

    @Test
    fun `срок на границах 30 и 3600 допустим, за ними — нет`() {
        assertEquals(30, ttl(30).seconds)
        assertEquals(3600, ttl(3600).seconds)
        listOf(29, 3601, 10, 0).forEach {
            assertEquals("INVALID_GATEWAY_CODE_TTL", assertFailsWith<DomainError> { ttl(it) }.code, it.toString())
        }
    }
}
