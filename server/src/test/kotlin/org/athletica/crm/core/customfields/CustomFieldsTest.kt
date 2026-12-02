package org.athletica.crm.core.customfields

import org.athletica.crm.api.appJson
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class CustomFieldsTest {
    // ─── CustomFieldValues.with ───────────────────────────────────────────────

    @Test
    fun `with возвращает UNKNOWN_CUSTOM_FIELD для неизвестного ключа`() {
        val cv = CustomFieldValues(listOf(CustomFieldDefinition.Text(fieldKey = key("name"), label = "name")))
        assertEquals("UNKNOWN_CUSTOM_FIELD", assertFailsWith<CommonDomainError> { cv.with(CustomFieldValue.Text(fieldKey = key("ghost"), value = "x")) }.code)
    }

    @Test
    fun `with возвращает CUSTOM_FIELD_TYPE_MISMATCH при несовпадении типа`() {
        val cv = CustomFieldValues(listOf(CustomFieldDefinition.Number(fieldKey = key("age"), label = "age")))
        assertEquals("CUSTOM_FIELD_TYPE_MISMATCH", assertFailsWith<CommonDomainError> { cv.with(CustomFieldValue.Text(fieldKey = key("age"), value = "not a number")) }.code)
    }

    @Test
    fun `with принимает Text для текстовых подтипов phone email url`() {
        val defs =
            listOf(
                CustomFieldDefinition.Phone(fieldKey = key("p"), label = "p"),
                CustomFieldDefinition.Email(fieldKey = key("e"), label = "e"),
                CustomFieldDefinition.Url(fieldKey = key("u"), label = "u"),
            )
        val cv = CustomFieldValues(defs)
        cv.with(
            listOf(
                CustomFieldValue.Text(key("p"), "+7..."),
                CustomFieldValue.Text(key("e"), "a@b"),
                CustomFieldValue.Text(key("u"), "https://x"),
            ),
        )
    }

    @Test
    fun `with перезаписывает существующее значение по ключу`() {
        val cv = CustomFieldValues(listOf(CustomFieldDefinition.Text(fieldKey = key("name"), label = "name")))
        val first = cv.with(CustomFieldValue.Text(key("name"), "first"))
        val second = first.with(CustomFieldValue.Text(key("name"), "second"))
        assertEquals(1, second.toList().size)
        assertEquals("second", (second[key("name")] as CustomFieldValue.Text).value)
    }

    // ─── round-trip через appJson ─────────────────────────────────────────────

    @Test
    fun `CustomFieldDefinition Select сериализуется и десериализуется через appJson`() {
        val original: CustomFieldDefinition =
            CustomFieldDefinition.Select(
                fieldKey = key("level"),
                label = "Уровень",
                options = listOf("beginner", "intermediate", "advanced"),
                isRequired = true,
            )
        val encoded = appJson.encodeToString(CustomFieldDefinition.serializer(), original)
        val decoded = appJson.decodeFromString(CustomFieldDefinition.serializer(), encoded)
        assertEquals(original, decoded)
    }

    @Test
    fun `CustomFieldDefinition Number с границами round-trip`() {
        val original: CustomFieldDefinition =
            CustomFieldDefinition.Number(
                fieldKey = key("age"),
                label = "age",
                minValue = 0,
                maxValue = 120,
            )
        val encoded = appJson.encodeToString(CustomFieldDefinition.serializer(), original)
        val decoded = appJson.decodeFromString(CustomFieldDefinition.serializer(), encoded)
        assertEquals(original, decoded)
    }

    @Test
    fun `CustomFieldValue Select round-trip через appJson`() {
        val original: CustomFieldValue = CustomFieldValue.Select(fieldKey = key("level"), value = "beginner")
        val encoded = appJson.encodeToString(CustomFieldValue.serializer(), original)
        val decoded = appJson.decodeFromString(CustomFieldValue.serializer(), encoded)
        assertEquals(original, decoded)
    }

    private fun key(value: String): CustomFieldKey = value.toFieldKey()
}
