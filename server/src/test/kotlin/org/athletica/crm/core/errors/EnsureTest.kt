package org.athletica.crm.core.errors

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertSame

/** Тесты проверок [ensure] и [ensureNotNull]. */
class EnsureTest {
    private val error = CommonDomainError("BROKEN", "сломано")

    @Test
    fun `ensure бросает переданную ошибку на ложном условии`() {
        assertSame(error, assertFailsWith<CommonDomainError> { ensure(false) { error } })
    }

    @Test
    fun `ensure пропускает истинное условие и даёт smart cast`() {
        val value: Any = "текст"
        ensure(value is String) { error }
        assertEquals(5, value.length)
    }

    @Test
    fun `ensureNotNull бросает переданную ошибку на null`() {
        val value: String? = null
        assertSame(error, assertFailsWith<CommonDomainError> { ensureNotNull(value) { error } })
    }

    @Test
    fun `ensureNotNull возвращает значение и даёт smart cast`() {
        val value: String? = "текст"
        assertEquals("текст", ensureNotNull(value) { error })
        assertEquals(5, value.length)
    }
}
