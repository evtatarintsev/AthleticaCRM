package org.athletica.crm.read.sessions

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.sessions.SessionStatus
import org.athletica.crm.schedule.ScheduleFixture
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals

/** DB-тесты детали занятия: статус из БД отдаётся значением [SessionStatus]. */
class DbSessionDetailViewTest {
    private val fixture = ScheduleFixture()
    private val view = DbSessionDetailView()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Статус детали занятия, вставленного со статусом [status] в БД. */
    private suspend fun statusOf(status: String): SessionStatus {
        fixture.setUp()
        val id =
            fixture.insertSession(
                fixture.insertGroup(),
                fixture.insertHall(),
                LocalDate(2026, 3, 2),
                LocalTime(10, 0),
                LocalTime(11, 0),
                status = status,
            )
        return fixture.inContext { view.detail(id) }.status
    }

    @Test
    fun `деталь отдаёт статус запланированного занятия`() =
        runTest {
            assertEquals(SessionStatus.SCHEDULED, statusOf("scheduled"))
        }

    @Test
    fun `деталь отдаёт статус отменённого занятия`() =
        runTest {
            assertEquals(SessionStatus.CANCELLED, statusOf("cancelled"))
        }
}
