package org.athletica.crm.read.auth

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.SessionListResponse
import org.athletica.crm.core.entityids.AuthSessionId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.auth.DbAuthSessions
import org.athletica.crm.employeeContext
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock
import kotlin.time.Duration.Companion.days
import kotlin.time.Instant

/** DB-тесты проекции активных сеансов сотрудника. */
class DbSessionListViewTest {
    private val orgId = OrgId.new()
    private val otherOrgId = OrgId.new()
    private val userId = UserId.new()
    private val employeeId = EmployeeId.new()
    private val foreignEmployeeId = EmployeeId.new()
    private val view = DbSessionListView()
    private val now = Clock.System.now()

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            listOf(orgId, otherOrgId).forEach {
                TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, 'Org')").bind("id", it).execute()
            }
            TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, 'u@example.com', 'x')").bind("id", userId).execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, user_id, name) VALUES (:id, :orgId, :userId, 'Анна')")
                .bind("id", employeeId).bind("orgId", orgId).bind("userId", userId).execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, name) VALUES (:id, :orgId, 'Чужой')")
                .bind("id", foreignEmployeeId).bind("orgId", otherOrgId).execute()
        }
    }

    /** Открывает сеанс сотрудника с последней активностью [at]. */
    private suspend fun open(at: Instant): AuthSessionId =
        TestPostgres.db.transaction { DbAuthSessions().new(userId, orgId, null, null, at, Instant.DISTANT_PAST) }
            .id

    /** Сеансы сотрудника [employee], запрошенные из сеанса [current]; [isOwner] — запрос делает владелец. */
    private suspend fun list(employee: EmployeeId, current: AuthSessionId?, isOwner: Boolean = false): SessionListResponse =
        run {
            TestPostgres.db.transaction {
                context(employeeContext(orgId = orgId, userId = userId, employeeId = employeeId, sessionId = current, isOwner = isOwner)) {
                    view.list(SessionListQuery(employee, now, 30.days))
                }
            }
        }

    @Test
    fun `сеансы от недавних к давним, текущий отмечен, давние скрыты`() =
        runTest {
            val older = open(now - 2.days)
            val recent = open(now - 1.days)
            open(now - 31.days)

            val items = list(employeeId, older).items
            assertEquals(listOf(recent, older), items.map { it.id })
            assertEquals(listOf(false, true), items.map { it.current })
        }

    @Test
    fun `сотрудник без сеансов — пустой список`() =
        runTest {
            assertEquals(emptyList(), list(employeeId, null).items)
        }

    @Test
    fun `сотрудник другой организации не найден`() =
        runTest {
            assertEquals("EMPLOYEE_NOT_FOUND", assertFailsWith<AppError> { list(foreignEmployeeId, null, isOwner = true) }.code)
        }

    @Test
    fun `чужие сеансы видит только владелец`() =
        runTest {
            assertEquals("PERMISSION_DENIED", assertFailsWith<AppError> { list(EmployeeId.new(), null) }.code)
        }
}
