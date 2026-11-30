package org.athletica.crm.domain.notifications

import kotlinx.serialization.json.Json
import org.athletica.crm.core.Lang
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Тесты текстов и хранения уведомления [ClientAppLoginSuspended]. */
class ClientAppLoginSuspendedTest {
    @Test
    fun `заголовок на русском и английском`() {
        assertEquals("Клиенты не могут войти в кабинет", ClientAppLoginSuspended.title(Lang.RU))
        assertEquals("Clients cannot sign in to the portal", ClientAppLoginSuspended.title(Lang.EN))
        assertTrue(ClientAppLoginSuspended.body(Lang.RU).contains("Пополните баланс"))
    }

    @Test
    fun `переживает сохранение в JSON`() {
        val json = Json.encodeToString<NotificationContent>(ClientAppLoginSuspended)

        assertEquals("""{"kind":"client_app_login_suspended"}""", json)
        assertEquals(ClientAppLoginSuspended, Json.decodeFromString<NotificationContent>(json))
    }
}
