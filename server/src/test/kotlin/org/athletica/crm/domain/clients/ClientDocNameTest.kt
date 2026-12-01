package org.athletica.crm.domain.clients

import org.athletica.crm.core.Lang
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs

/** Проверки правил названия документа клиента [ClientDocName]. */
class ClientDocNameTest {
    /** Результат разбора [raw] как названия документа. */
    private fun parse(raw: String) = ClientDocName.from(raw, Lang.RU)

    /** Код ошибки разбора [raw]. */
    private fun errorCode(raw: String): String = assertIs<CommonDomainError>(assertFailsWith<AppError> { parse(raw) }).code

    @Test
    fun `пробелы по краям обрезаются`() {
        assertEquals("Договор", parse("  Договор  ").value)
    }

    @Test
    fun `пустое и пробельное название отклоняются`() {
        assertEquals("DOC_NAME_REQUIRED", errorCode(""))
        assertEquals("DOC_NAME_REQUIRED", errorCode("   "))
    }

    @Test
    fun `255 символов допустимо, 256 отклоняется`() {
        parse("а".repeat(255))
        assertEquals("DOC_NAME_TOO_LONG", errorCode("а".repeat(256)))
    }
}
