package org.athletica.crm.core.customfields

import kotlinx.serialization.SerializationException
import org.athletica.crm.api.appJson
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class CustomFieldKeyTest {
    // ─── from ────────────────────────────────────────────────────────────────

    @Test
    fun `from принимает строчные латинские буквы`() {
        assertEquals("first_name", CustomFieldKey.from("first_name").value)
    }

    @Test
    fun `from принимает одиночный символ`() {
        assertEquals("a", CustomFieldKey.from("a").value)
    }

    @Test
    fun `from принимает только подчёркивания`() {
        assertEquals("___", CustomFieldKey.from("___").value)
    }

    @Test
    fun `from отвергает заглавные буквы`() {
        val left = assertFailsWith<CommonDomainError> { CustomFieldKey.from("FirstName") }
        assertEquals("INVALID_FIELD_KEY", left.code)
    }

    @Test
    fun `from отвергает цифры`() {
        assertFailsWith<CommonDomainError> { CustomFieldKey.from("field1") }
    }

    @Test
    fun `from отвергает дефис`() {
        assertFailsWith<CommonDomainError> { CustomFieldKey.from("with-dash") }
    }

    @Test
    fun `from отвергает пустую строку`() {
        assertFailsWith<CommonDomainError> { CustomFieldKey.from("") }
    }

    @Test
    fun `from отвергает пробелы`() {
        assertFailsWith<CommonDomainError> { CustomFieldKey.from("first name") }
    }

    @Test
    fun `String toFieldKey эквивалентен from`() {
        val viaExtension = "first_name".toFieldKey()
        val viaCompanion = CustomFieldKey.from("first_name")
        assertEquals(viaCompanion, viaExtension)
    }

    @Test
    fun `toString возвращает значение ключа`() {
        val k = CustomFieldKey.from("custom_key")
        assertEquals("custom_key", k.toString())
    }

    // ─── сериализация ─────────────────────────────────────────────────────────

    @Test
    fun `сериализуется как обычная JSON-строка`() {
        val k = CustomFieldKey.from("first_name")
        val encoded = appJson.encodeToString(CustomFieldKey.serializer(), k)
        assertEquals("\"first_name\"", encoded)
    }

    @Test
    fun `десериализует валидную строку`() {
        val decoded = appJson.decodeFromString(CustomFieldKey.serializer(), "\"first_name\"")
        assertEquals("first_name", decoded.value)
    }

    @Test
    fun `десериализация невалидной строки бросает SerializationException`() {
        assertFailsWith<SerializationException> {
            appJson.decodeFromString(CustomFieldKey.serializer(), "\"BadKey\"")
        }
    }

    @Test
    fun `десериализация JSON с цифрами бросает SerializationException`() {
        assertFailsWith<SerializationException> {
            appJson.decodeFromString(CustomFieldKey.serializer(), "\"field1\"")
        }
    }

    @Test
    fun `round-trip через сериализацию сохраняет значение`() {
        val original = CustomFieldKey.from("abc_def")
        val encoded = appJson.encodeToString(CustomFieldKey.serializer(), original)
        val decoded = appJson.decodeFromString(CustomFieldKey.serializer(), encoded)
        assertEquals(original, decoded)
    }

    @Test
    fun `десериализация невалидного fieldKey внутри CustomFieldDefinition бросает SerializationException`() {
        val json = """{"fieldType":"text","fieldKey":"BadKey","label":"x","isRequired":false,"isSearchable":false,"isSortable":false}"""
        assertFailsWith<SerializationException> {
            appJson.decodeFromString(CustomFieldDefinition.serializer(), json)
        }
    }
}
