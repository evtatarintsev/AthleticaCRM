package org.athletica.crm.domain.events

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.attendance.ParticipationKind
import org.athletica.crm.core.entityids.AttendanceLabelId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.SessionId
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.uuid.Uuid

/**
 * Совместимость событий, которые пишет Rust-сервер (`server-rs`, `domain::events`), с [DomainEventBus]:
 * эталоны payload из `server-rs/crates/domain/testdata/events` (их же сверяет тест Rust) доходят до
 * обработчика и совпадают с тем, что записал бы Kotlin.
 */
class RustEventPayloadsTest {
    private val bus = DomainEventBus()

    /** Эталон payload события [name]; тесты запускаются из каталога `server/`. */
    private fun golden(name: String): String = File("../server-rs/crates/domain/testdata/events/$name.json").readText()

    /** Идентификатор эталона с последней цифрой [n]. */
    private fun id(n: Int): Uuid = Uuid.parse("0190a1b2-c3d4-7e5f-8a9b-00000000000$n")

    /** Событие [expected] из эталона: обработчик получает его из payload, а запись Kotlin совпадает с эталоном. */
    private suspend inline fun <reified E : DomainEvent> assertCompatible(expected: E) {
        val name = E::class.simpleName!!
        var received: E? = null
        bus.on<E> { _, event -> received = event }
        bus.dispatch(DomainEventRecord(Uuid.generateV7(), OrgId.new(), name, golden(name), 0))
        assertEquals(expected, assertNotNull(received))
        assertEquals(Json.parseToJsonElement(golden(name)), Json.parseToJsonElement(bus.json.encodeToString<DomainEvent>(expected)))
    }

    @Test
    fun `SessionCompleted из Rust доходит до обработчика`() =
        runTest {
            assertCompatible(
                SessionCompleted(
                    sessionId = SessionId(id(1)),
                    groupId = GroupId(id(2)),
                    date = LocalDate(2026, 12, 7),
                    participants =
                        listOf(
                            CompletedParticipant(ClientId(id(3)), ParticipationKind.REGULAR, AttendancePresence.PRESENT, emptyList()),
                            CompletedParticipant(
                                ClientId(id(4)),
                                ParticipationKind.ONE_TIME,
                                AttendancePresence.ABSENT,
                                listOf(AttendanceLabelId(id(5)), AttendanceLabelId(id(6))),
                            ),
                        ),
                    completedBy = EmployeeId(id(7)),
                ),
            )
        }

    @Test
    fun `AttendanceMarked из Rust доходит до обработчика`() =
        runTest {
            assertCompatible(
                AttendanceMarked(
                    sessionId = SessionId(id(1)),
                    clientId = ClientId(id(3)),
                    mark = AttendanceMarkSnapshot(AttendancePresence.PRESENT, listOf(AttendanceLabelId(id(5)))),
                    markedBy = EmployeeId(id(7)),
                ),
            )
        }

    @Test
    fun `AttendanceChanged из Rust со снятой отметкой доходит до обработчика`() =
        runTest {
            assertCompatible(
                AttendanceChanged(
                    sessionId = SessionId(id(1)),
                    clientId = ClientId(id(4)),
                    previous = AttendanceMarkSnapshot(AttendancePresence.ABSENT, listOf(AttendanceLabelId(id(5)), AttendanceLabelId(id(6)))),
                    current = AttendanceMarkSnapshot(null, emptyList()),
                    changedBy = EmployeeId(id(7)),
                ),
            )
        }
}
