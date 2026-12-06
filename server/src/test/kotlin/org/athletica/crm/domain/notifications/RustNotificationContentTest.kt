package org.athletica.crm.domain.notifications

import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.MembershipId
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.uuid.Uuid

/**
 * Совместимость `notifications.content`, который пишут и читают обе реализации: эталоны из
 * `server-rs/crates/domain/testdata/notifications` (их же сверяет тест Rust `notifications::tests`) разбираются в
 * [NotificationContent] и совпадают с записью Kotlin.
 */
class RustNotificationContentTest {
    /** Эталон вида [kind]; тесты запускаются из каталога `server/`. */
    private fun golden(kind: String): String = File("../server-rs/crates/domain/testdata/notifications/$kind.json").readText()

    /** Идентификатор эталона с последней цифрой [n]. */
    private fun id(n: Int): Uuid = Uuid.parse("0190a1b2-c3d4-7e5f-8a9b-00000000000$n")

    /** Эталон [kind] разбирается в [expected], а запись [expected] совпадает с эталоном. */
    private fun assertCompatible(
        kind: String,
        expected: NotificationContent,
    ) {
        assertEquals(expected, Json.decodeFromString<NotificationContent>(golden(kind)))
        assertEquals(Json.parseToJsonElement(golden(kind)), Json.parseToJsonElement(Json.encodeToString<NotificationContent>(expected)))
    }

    @Test
    fun `email_confirmed совместим с Rust`() = assertCompatible("email_confirmed", EmailConfirmed("owner@example.com"))

    @Test
    fun `group_schedule_changed совместим с Rust`() =
        assertCompatible(
            "group_schedule_changed",
            GroupScheduleChanged(GroupId(id(1)), "Йога", LocalDate(2026, 10, 12), "Анна Иванова"),
        )

    @Test
    fun `membership_close_pending совместим с Rust`() =
        assertCompatible(
            "membership_close_pending",
            MembershipClosePending(ClientId(id(2)), MembershipId(id(3)), "8 занятий"),
        )

    @Test
    fun `client_app_login_suspended совместим с Rust`() = assertCompatible("client_app_login_suspended", ClientAppLoginSuspended)
}
