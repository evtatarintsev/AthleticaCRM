package org.athletica.crm.read.employees

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.EmployeeAccessStatus
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Instant
import kotlin.uuid.Uuid

/** Тесты read-проекции списка сотрудников: скоуп организации, сортировка и названия ролей. */
class DbEmployeeListViewTest {
    private val orgId = OrgId.new()
    private val otherOrgId = OrgId.new()

    private val view = DbEmployeeListView()

    private val ctx =
        employeeContext(
            lang = Lang.RU,
            orgId = orgId,
            currency = Currency.RUB,
            userId = UserId.new(),
            branchId = BranchId.new(),
            employeeId = EmployeeId.new(),
            username = "test@example.com",
            clientIp = null,
            permissions = EmployeePermission(),
        )

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", "Org").execute()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", otherOrgId).bind("name", "Other Org").execute()
        }
    }

    /** Вставляет сотрудника [name] в организацию [org]; [isOwner] — признак владельца. */
    private suspend fun insertEmployee(name: String, org: OrgId = orgId, isOwner: Boolean = false): EmployeeId =
        run {
            val id = EmployeeId.new()
            TestPostgres.db
                .sql("INSERT INTO employees (id, org_id, name, is_owner) VALUES (:id, :orgId, :name, :isOwner)")
                .bind("id", id).bind("orgId", org).bind("name", name).bind("isOwner", isOwner)
                .execute()
            return id
        }

    /** Создаёт роль [name] и назначает её сотруднику [employeeId]. */
    private suspend fun assignRole(employeeId: EmployeeId, name: String): Uuid =
        run {
            val roleId = Uuid.random()
            TestPostgres.db
                .sql("INSERT INTO roles (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", roleId).bind("orgId", orgId).bind("name", name)
                .execute()
            TestPostgres.db
                .sql("INSERT INTO employee_roles (employee_id, role_id) VALUES (:employeeId, :roleId)")
                .bind("employeeId", employeeId).bind("roleId", roleId)
                .execute()
            return roleId
        }

    private suspend fun list(now: Instant = NOW) =
        run {
            TestPostgres.db.transaction { context(ctx) { view.list(EmployeeListQuery(now)) } }
        }

    @Test
    fun `возвращает пустой список если сотрудников нет`() =
        runTest {
            val response = list()

            assertTrue(response.employees.isEmpty())
            assertEquals(0, response.total)
        }

    @Test
    fun `возвращает только сотрудников своей организации`() =
        runTest {
            insertEmployee("Свой")
            insertEmployee("Чужой", org = otherOrgId)

            val response = list()

            assertEquals(listOf("Свой"), response.employees.map { it.name })
            assertEquals(1, response.total)
        }

    @Test
    fun `возвращает владельца первым, остальных по имени`() =
        runTest {
            insertEmployee("Яков")
            insertEmployee("Антон")
            insertEmployee("Михаил")
            insertEmployee("Борис", isOwner = true)

            val response = list()

            assertEquals(listOf("Борис", "Антон", "Михаил", "Яков"), response.employees.map { it.name })
            assertTrue(response.employees.first().isOwner)
        }

    @Test
    fun `отдаёт телефон и email сотрудника`() =
        runTest {
            val id = insertEmployee("Анна")
            TestPostgres.db
                .sql("UPDATE employees SET phone_no = '+79990001122', email = 'anna@example.com' WHERE id = :id")
                .bind("id", id)
                .execute()
            insertEmployee("Борис")

            val response = list()

            assertEquals(listOf("+79990001122" to "anna@example.com", null to null), response.employees.map { it.phoneNo to it.email })
        }

    @Test
    fun `включает названия ролей каждого сотрудника`() =
        runTest {
            val withRole = insertEmployee("Сотрудник")
            insertEmployee("Без ролей")
            val roleId = assignRole(withRole, "Администратор")

            val employees = list().employees.associateBy { it.name }

            assertEquals(1, employees.getValue("Сотрудник").roles.size)
            assertEquals(roleId, employees.getValue("Сотрудник").roles.first().id)
            assertEquals("Администратор", employees.getValue("Сотрудник").roles.first().name)
            assertTrue(employees.getValue("Без ролей").roles.isEmpty())
        }

    /**
     * Выдаёт сотруднику [id] логин; [lastSeenAgo] — давность последней активности относительно [NOW],
     * [blocked] — признак блокировки.
     */
    private suspend fun grantAccess(id: EmployeeId, lastSeenAgo: Duration? = null, blocked: Boolean = false) =
        run {
            val userId = UserId.new()
            TestPostgres.db
                .sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId).bind("login", "$userId@example.com").bind("hash", "x")
                .execute()
            TestPostgres.db
                .sql("UPDATE employees SET user_id = :userId, last_seen_at = :lastSeen, blocked_at = :blockedAt WHERE id = :id")
                .bind("userId", userId)
                .bind("lastSeen", lastSeenAgo?.let { NOW - it })
                .bind("blockedAt", if (blocked) NOW else null)
                .bind("id", id)
                .execute()
        }

    @Test
    fun `статус выводится из логина, активности и блокировки`() =
        runTest {
            insertEmployee("А без доступа")
            grantAccess(insertEmployee("Б не входил"))
            grantAccess(insertEmployee("В активен"), lastSeenAgo = 3.hours)
            grantAccess(insertEmployee("Г заблокирован"), lastSeenAgo = 1.minutes, blocked = true)

            val items = list().employees

            assertEquals(
                listOf(EmployeeAccessStatus.NO_ACCESS, EmployeeAccessStatus.INVITED, EmployeeAccessStatus.ACTIVE, EmployeeAccessStatus.BLOCKED),
                items.map { it.status },
            )
            assertNull(items[1].lastSeenAt)
            assertEquals(NOW - 3.hours, items[2].lastSeenAt)
            assertFalse(items[3].online)
        }

    @Test
    fun `в сети при активности не старше 5 минут`() =
        runTest {
            grantAccess(insertEmployee("А недавно"), lastSeenAgo = 2.minutes)
            grantAccess(insertEmployee("Б давно"), lastSeenAgo = 10.minutes)

            val items = list().employees

            assertTrue(items[0].online)
            assertFalse(items[1].online)
            assertEquals(NOW - 10.minutes, items[1].lastSeenAt)
        }

    private companion object {
        /** Момент запроса списка в тестах. */
        val NOW = Instant.parse("2026-11-20T12:00:00Z")
    }
}
