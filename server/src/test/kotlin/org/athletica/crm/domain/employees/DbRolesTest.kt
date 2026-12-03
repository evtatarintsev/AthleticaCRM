package org.athletica.crm.domain.employees

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.uuid.Uuid

class DbRolesTest {
    private val orgId = OrgId.new()
    private val otherOrgId = OrgId.new()
    private val employeeId = EmployeeId.new()
    private val otherEmployeeId = EmployeeId.new()

    private val ctx = employeeContext(lang = Lang.EN, orgId = orgId, currency = Currency.RUB, userId = UserId.new(), branchId = BranchId.new(), employeeId = employeeId, username = "user@example.com", clientIp = "127.0.0.1", permissions = EmployeePermission(), isOwner = true)
    private val otherCtx = employeeContext(lang = Lang.EN, orgId = otherOrgId, currency = Currency.RUB, userId = UserId.new(), branchId = BranchId.new(), employeeId = otherEmployeeId, username = "user@example.com", clientIp = "127.0.0.1", permissions = EmployeePermission(), isOwner = true)

    private lateinit var roles: DbRoles

    @Before
    fun setUp() {
        TestPostgres.truncate()
        roles = DbRoles()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", "Org 1").execute()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", otherOrgId).bind("name", "Org 2").execute()
        }
    }

    // ─── list ─────────────────────────────────────────────────────────────────

    @Test
    fun `list возвращает пустой список если ролей нет`() =
        runTest {
            val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
            assertTrue(list.isEmpty())
        }

    @Test
    fun `list возвращает только роли своей организации`() =
        runTest {
            TestPostgres.db.transaction {
                context(ctx) { roles.new(EmployeeRole(Uuid.random(), testName("Тренер"), emptySet())) }
            }
            TestPostgres.db.transaction {
                context(otherCtx) { roles.new(EmployeeRole(Uuid.random(), testName("Менеджер"), emptySet())) }
            }
            val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
            assertEquals(1, list.size)
            assertEquals("Тренер", list.first().name.value)
        }

    @Test
    fun `list возвращает несколько ролей`() =
        runTest {
            TestPostgres.db.transaction {
                context(ctx) {
                    roles.new(EmployeeRole(Uuid.random(), testName("Тренер"), emptySet()))
                    roles.new(EmployeeRole(Uuid.random(), testName("Менеджер"), emptySet()))
                    roles.new(EmployeeRole(Uuid.random(), testName("Администратор"), emptySet()))
                }
            }
            val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
            assertEquals(3, list.size)
        }

    // ─── new ──────────────────────────────────────────────────────────────────

    @Test
    fun `new создаёт роль без прав`() =
        runTest {
            val id = Uuid.random()
            run {
                TestPostgres.db.transaction {
                    context(ctx) { roles.new(EmployeeRole(id, testName("Тренер"), emptySet())) }
                }
                val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
                assertEquals(1, list.size)
                assertEquals(id, list.first().id)
                assertEquals("Тренер", list.first().name.value)
                assertTrue(list.first().permissions.isEmpty())
            }
        }

    @Test
    fun `new создаёт роль с правами`() =
        runTest {
            val id = Uuid.random()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        roles.new(EmployeeRole(id, testName("Менеджер"), setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE)))
                    }
                }
                val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
                assertEquals(1, list.size)
                assertEquals(setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE), list.first().permissions)
            }
        }

    @Test
    fun `new создаёт роль с несколькими правами`() =
        runTest {
            val id = Uuid.random()
            val permissions = UserPermission.entries.toSet()
            run {
                TestPostgres.db.transaction {
                    context(ctx) { roles.new(EmployeeRole(id, testName("Суперменеджер"), permissions)) }
                }
                val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
                assertEquals(permissions, list.first().permissions)
            }
        }

    @Test
    fun `new не смешивает права разных ролей`() =
        runTest {
            val id1 = Uuid.random()
            val id2 = Uuid.random()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        roles.new(EmployeeRole(id1, testName("Роль с правами"), setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE)))
                        roles.new(EmployeeRole(id2, testName("Роль без прав"), emptySet()))
                    }
                }
                val list = TestPostgres.db.transaction { context(ctx) { roles.list() } }
                val role1 = list.first { it.id == id1 }
                val role2 = list.first { it.id == id2 }
                assertEquals(setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE), role1.permissions)
                assertTrue(role2.permissions.isEmpty())
            }
        }

    @Test
    fun `update роли чужой организации падает ROLE_NOT_FOUND и не трогает её права`() =
        runTest {
            val id = Uuid.random()
            TestPostgres.db.transaction {
                context(otherCtx) { roles.new(EmployeeRole(id, testName("Менеджер"), setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE))) }
            }

            val error =
                assertFailsWith<CommonDomainError> {
                    TestPostgres.db.transaction { context(ctx) { roles.update(EmployeeRole(id, testName("Захват"), emptySet())) } }
                }

            assertEquals("ROLE_NOT_FOUND", error.code)
            val kept = TestPostgres.db.transaction { context(otherCtx) { roles.list() } }.single()
            assertEquals(setOf(UserPermission.CAN_VIEW_CLIENT_BALANCE), kept.permissions)
        }

    @Test
    fun `не владелец не создаёт и не меняет роли, даже со всеми правами`() =
        runTest {
            val role = EmployeeRole(Uuid.random(), testName("Тренер"), emptySet())
            TestPostgres.db.transaction { context(ctx) { roles.new(role) } }
            val staff = employeeContext(orgId = orgId, permissions = EmployeePermission(emptyList(), UserPermission.entries.toSet(), emptySet()))

            val created = assertFailsWith<CommonDomainError> { TestPostgres.db.transaction { context(staff) { roles.new(EmployeeRole(Uuid.random(), testName("Своя"), UserPermission.entries.toSet())) } } }
            val updated = assertFailsWith<CommonDomainError> { TestPostgres.db.transaction { context(staff) { roles.update(role.copy(permissions = setOf(UserPermission.CAN_MANAGE_FINANCE))) } } }

            assertEquals("PERMISSION_DENIED", created.code)
            assertEquals("PERMISSION_DENIED", updated.code)
            assertEquals(listOf(role), TestPostgres.db.transaction { context(ctx) { roles.list() } })
        }
}
