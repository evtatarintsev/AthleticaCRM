package org.athletica.crm.domain.clientapp.codes

import org.athletica.crm.domain.clientcontacts.PhoneDigits
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Тесты правила региона входа звонком [callCheckSupported]. */
class CallCheckTest {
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
