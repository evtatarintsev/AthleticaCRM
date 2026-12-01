package org.athletica.crm.core.widgets

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import org.athletica.crm.core.errors.DomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class WidgetHorizonTest {
    @Test
    fun `горизонт принимает значения от 7 до 90 включительно`() {
        listOf(6, 91).forEach {
            assertFailsWith<DomainError> { WidgetHorizon.from(it) }
            assertFailsWith<SerializationException> { Json.decodeFromString<WidgetHorizon>(it.toString()) }
        }
        listOf(7, 90).forEach {
            assertEquals(it, Json.decodeFromString<WidgetHorizon>(it.toString()).days)
        }
    }

    @Test
    fun `горизонт по умолчанию — 30 дней`() {
        assertEquals(30, WidgetHorizon.DEFAULT.days)
    }
}
