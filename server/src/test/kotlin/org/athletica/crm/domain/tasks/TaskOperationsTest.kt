package org.athletica.crm.domain.tasks

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.EmailAddress
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.AuthSessionId
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.domain.employees.Employee
import org.athletica.crm.domain.employees.EmployeeAccess
import org.athletica.crm.domain.employees.EmployeeBranchAccess
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.domain.employees.EmployeePermissionSelection
import org.athletica.crm.domain.employees.EmployeeRole
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asString
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.time.Clock
import kotlin.time.Instant

/** Тесты операций над агрегатом задачи: status, assignTo, unassign, bulk-сценарии и проверки прав. */
class TaskOperationsTest {
    private val orgId = OrgId.new()
    private val userId = UserId.new()
    private val employeeId = EmployeeId.new()
    private val otherEmployeeId = EmployeeId.new()
    private val thirdEmployeeId = EmployeeId.new()
    private val branchId = BranchId.new()

    private val tasks = DbTasks(Clock.System)

    private fun ctx(
        id: EmployeeId = employeeId,
        permission: EmployeePermission = EmployeePermission(),
    ) = employeeContext(
        lang = Lang.RU,
        userId = userId,
        orgId = orgId,
        branchId = branchId,
        employeeId = id,
        username = "test@example.com",
        clientIp = null,
        currency = Currency.RUB,
        permissions = permission,
    )

    private val ctx = ctx()
    private val otherCtx = ctx(id = otherEmployeeId)
    private val ctxWithManage =
        ctx(permission = EmployeePermission(emptyList(), setOf(UserPermission.CAN_MANAGE_TASKS), emptySet()))

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", "Org").execute()
            TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId).bind("login", "test@example.com").bind("hash", "hash").execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", employeeId).bind("orgId", orgId).bind("name", "Иван").execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", otherEmployeeId).bind("orgId", orgId).bind("name", "Пётр").execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", thirdEmployeeId).bind("orgId", orgId).bind("name", "Анна").execute()
        }
    }

    private suspend fun taskStatusFromDb(taskId: TaskId): String =
        run {
            TestPostgres.db
                .sql("SELECT status FROM tasks WHERE id = :id")
                .bind("id", taskId)
                .firstOrNull { row -> row.asString("status") } ?: ""
        }

    private suspend fun taskCompletedAt(taskId: TaskId): String? =
        run {
            TestPostgres.db
                .sql("SELECT COALESCE(completed_at::text, '') AS ca FROM tasks WHERE id = :id")
                .bind("id", taskId)
                .firstOrNull { row -> row.asString("ca") }
                ?.takeIf { it.isNotEmpty() }
        }

    private fun employeeStub(id: EmployeeId): Employee =
        object : Employee {
            override val id = id
            override val name = "Stub"
            override val avatarId: UploadId? = null
            override val isOwner = false
            override val access: EmployeeAccess = EmployeeAccess.NoLogin
            override val joinedAt: Instant = Clock.System.now()
            override val phoneNo: String? = null
            override val email: EmailAddress? = null
            override val roles = emptyList<EmployeeRole>()
            override val availableBranches: EmployeeBranchAccess = EmployeeBranchAccess.All

            override fun hasPermission(p: UserPermission): Boolean = false

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun save() = Unit

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun invite(email: EmailAddress, password: String) = Unit

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun block() = Unit

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun unblock() = Unit

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun terminateSession(sessionId: AuthSessionId) = Unit

            context(ctx: EmployeeRequestContext, tr: Transaction)
            override suspend fun withNew(
                newName: NonBlankName,
                newPermissions: EmployeePermissionSelection,
                newAvatarId: UploadId?,
                newPhoneNo: String?,
                newEmail: EmailAddress?,
                newAvailableBranches: EmployeeBranchAccess,
            ): Employee = this
        }

    // ─── массовая смена статуса ───────────────────────────────────────────────

    @Test
    fun `status меняет статус у нескольких задач`() =
        runTest {
            val id1 = TaskId.new()
            val id2 = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(id1, testName("Задача 1"), "", null, null, null)
                        tasks.new(id2, testName("Задача 2"), "", null, null, null)
                    }
                }
            }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.byIds(listOf(id1, id2))
                            .map { context(ctx) { it.moveTo(TaskState.InProgress) } }
                            .forEach { it.save() }
                    }
                }
            }

            assertEquals("IN_PROGRESS", taskStatusFromDb(id1))
            assertEquals("IN_PROGRESS", taskStatusFromDb(id2))
        }

    @Test
    fun `complete проставляет completedAt у нескольких задач`() =
        runTest {
            val id1 = TaskId.new()
            val id2 = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(id1, testName("Задача 1"), "", null, null, null)
                        tasks.new(id2, testName("Задача 2"), "", null, null, null)
                    }
                }
            }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.byIds(listOf(id1, id2))
                            .map { context(ctx) { it.complete() } }
                            .forEach { it.save() }
                    }
                }
            }

            assertNotNull(taskCompletedAt(id1))
            assertNotNull(taskCompletedAt(id2))
        }

    // ─── массовое переназначение исполнителя ──────────────────────────────────

    @Test
    fun `assignTo переназначает исполнителя у нескольких задач`() =
        runTest {
            val id1 = TaskId.new()
            val id2 = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(id1, testName("Задача 1"), "", null, null, null)
                        tasks.new(id2, testName("Задача 2"), "", null, null, null)
                    }
                }
            }

            val thirdEmployee = employeeStub(thirdEmployeeId)
            run {
                TestPostgres.db.transaction {
                    context(ctxWithManage) {
                        tasks.byIds(listOf(id1, id2))
                            .map { context(ctxWithManage) { it.assignTo(thirdEmployee) } }
                            .forEach { it.save() }
                    }
                }
            }

            val loaded1 =
                run {
                    TestPostgres.db.transaction { context(ctx) { tasks.byId(id1) } }
                }
            val loaded2 =
                run {
                    TestPostgres.db.transaction { context(ctx) { tasks.byId(id2) } }
                }

            assertEquals(thirdEmployeeId, loaded1.assigneeId)
            assertEquals(thirdEmployeeId, loaded2.assigneeId)
        }

    @Test
    fun `только один конкурентный запрос может взять неназначенную задачу`() =
        runTest {
            val id = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) { tasks.new(id, testName("Системная задача"), "", null, null, null) }
                }
            }

            val loadedByBoth = CompletableDeferred<Unit>()
            val readyCount = java.util.concurrent.atomic.AtomicInteger(0)
            val attempts =
                coroutineScope {
                    listOf(ctx, otherCtx).map { claimant ->
                        async {
                            claimant to
                                runCatching {
                                    TestPostgres.db.transaction {
                                        context(claimant) {
                                            val staleTask = tasks.byId(id)
                                            val claim = context(claimant) { staleTask.assignTo(employeeStub(claimant.employee.id)) }
                                            if (readyCount.incrementAndGet() == 2) loadedByBoth.complete(Unit)
                                            loadedByBoth.await()
                                            claim.save()
                                        }
                                    }
                                }
                        }
                    }.map { it.await() }
                }

            assertEquals(1, attempts.count { it.second.isSuccess })
            assertEquals(1, attempts.count { it.second.isFailure })
            val savedAssignee =
                run {
                    TestPostgres.db.transaction { context(ctx) { tasks.byId(id).assigneeId } }
                }
            assertEquals(attempts.single { it.second.isSuccess }.first.employee.id, savedAssignee)
        }

    @Test
    fun `unassign снимает исполнителя`() =
        runTest {
            val id1 = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(id1, testName("Задача"), "", null, null, null)
                    }
                }
            }

            val otherEmployee = employeeStub(otherEmployeeId)
            run {
                TestPostgres.db.transaction {
                    context(ctxWithManage) {
                        val assigned = context(ctxWithManage) { tasks.byId(id1).assignTo(otherEmployee) }
                        assigned.save()
                    }
                }
            }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        val unassigned = context(ctx) { tasks.byId(id1).unassign() }
                        unassigned.save()
                    }
                }
            }

            val loaded =
                run {
                    TestPostgres.db.transaction { context(ctx) { tasks.byId(id1) } }
                }

            assertNull(loaded.assigneeId)
        }

    // ─── проверка прав ────────────────────────────────────────────────────────

    @Test
    fun `status без прав отклоняет всю операцию если хоть одна задача чужая`() =
        runTest {
            val myTaskId = TaskId.new()
            val foreignTaskId = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(myTaskId, testName("Моя задача"), "", null, null, null)
                    }
                }
            }
            run {
                TestPostgres.db.transaction {
                    context(otherCtx) {
                        tasks.new(foreignTaskId, testName("Чужая задача"), "", null, null, null)
                    }
                }
            }

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.byIds(listOf(myTaskId, foreignTaskId))
                                .map { context(ctx) { it.moveTo(TaskState.InProgress) } }
                                .forEach { it.save() }
                        }
                    }
                }

            result
            assertEquals("PERMISSION_DENIED", result.code)
            assertEquals("PENDING", taskStatusFromDb(myTaskId))
            assertEquals("PENDING", taskStatusFromDb(foreignTaskId))
        }

    @Test
    fun `status с CAN_MANAGE_TASKS разрешает редактировать чужие задачи`() =
        runTest {
            val foreignTaskId = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(otherCtx) {
                        tasks.new(foreignTaskId, testName("Чужая задача"), "", null, null, null)
                    }
                }
            }

            run {
                TestPostgres.db.transaction {
                    context(ctxWithManage) {
                        tasks.byIds(listOf(foreignTaskId))
                            .map { context(ctxWithManage) { it.complete() } }
                            .forEach { it.save() }
                    }
                }
            }

            assertEquals("COMPLETED", taskStatusFromDb(foreignTaskId))
        }
}
