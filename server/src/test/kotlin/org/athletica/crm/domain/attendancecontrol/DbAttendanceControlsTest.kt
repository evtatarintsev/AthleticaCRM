package org.athletica.crm.domain.attendancecontrol

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.SessionsFixture
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.employeeContext
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs

/** DB-тесты настроек контроля посещаемости: значения по умолчанию, сохранение, изоляция, диапазон окна. */
class DbAttendanceControlsTest {
    private val first = SessionsFixture()
    private val second = SessionsFixture()
    private val repository = DbAttendanceControls()

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            first.setUp()
            second.setUp()
        }
    }

    private suspend fun current(fixture: SessionsFixture): AttendanceControl =
        run {
            TestPostgres.db.transaction {
                context(employeeContext(orgId = fixture.orgId), this) { repository.current() }
            }
        }

    private suspend fun save(fixture: SessionsFixture, enabled: Boolean, minutes: Int) {
        TestPostgres.db.transaction {
            context(employeeContext(orgId = fixture.orgId), this) {
                val delay = JournalCloseDelay.from(minutes)
                repository.current().withNew(enabled, delay).save()
            }
        }
    }

    @Test
    fun `без сохранения действуют значения по умолчанию`() =
        runTest {
            val settings = current(first)
            assertEquals(true, settings.overdueTaskEnabled)
            assertEquals(120, settings.overdueTaskDelay.minutes)
        }

    @Test
    fun `сохранённые настройки читаются и не влияют на другую организацию`() =
        runTest {
            save(first, enabled = false, minutes = 240)
            save(first, enabled = false, minutes = 300)

            val saved = current(first)
            assertEquals(false, saved.overdueTaskEnabled)
            assertEquals(300, saved.overdueTaskDelay.minutes)
            assertEquals(true, current(second).overdueTaskEnabled)
        }

    @Test
    fun `окно вне диапазона отклоняется`() {
        listOf(5, 14, 10081).forEach {
            val error = assertFailsWith<AppError> { JournalCloseDelay.from(it) }
            assertEquals("INVALID_JOURNAL_CLOSE_DELAY", assertIs<CommonDomainError>(error).code)
        }
        listOf(15, 10080).forEach { JournalCloseDelay.from(it) }
    }
}
