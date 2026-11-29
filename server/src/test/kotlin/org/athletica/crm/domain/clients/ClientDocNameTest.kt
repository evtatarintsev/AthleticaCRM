package org.athletica.crm.domain.clients

import arrow.core.Either
import arrow.core.raise.context.either
import org.athletica.crm.core.Lang
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

/** Проверки правил названия документа клиента [ClientDocName]. */
class ClientDocNameTest {
    /** Результат разбора [raw] как названия документа. */
    private fun parse(raw: String) = either { ClientDocName.from(raw, Lang.RU) }

    /** Код ошибки разбора [raw]. */
    private fun errorCode(raw: String): String = assertIs<CommonDomainError>(assertIs<Either.Left<*>>(parse(raw)).value).code

    @Test
    fun `пробелы по краям обрезаются`() {
        assertEquals("Договор", assertIs<Either.Right<ClientDocName>>(parse("  Договор  ")).value.value)
    }

    @Test
    fun `пустое и пробельное название отклоняются`() {
        assertEquals("DOC_NAME_REQUIRED", errorCode(""))
        assertEquals("DOC_NAME_REQUIRED", errorCode("   "))
    }

    @Test
    fun `255 символов допустимо, 256 отклоняется`() {
        assertIs<Either.Right<ClientDocName>>(parse("а".repeat(255)))
        assertEquals("DOC_NAME_TOO_LONG", errorCode("а".repeat(256)))
    }
}
