package org.athletica.crm.domain.tasks

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.domain.memberships.MutableClock
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asString
import org.athletica.crm.testName
import org.junit.Before
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.hours
import kotlin.time.Instant
import kotlin.uuid.Uuid

class DbTasksTest {
    private val orgId = OrgId.new()
    private val userId = UserId.new()
    private val employeeId = EmployeeId.new()
    private val otherEmployeeId = EmployeeId.new()
    private val branchId = BranchId.new()

    private val clock = MutableClock(Instant.parse("2026-11-20T09:00:00Z"))
    private val completedAt = Instant.parse("2026-11-21T15:30:00Z")
    private val tasks = DbTasks(clock)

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
    private val ctxManage = ctx(permission = EmployeePermission(emptyList(), setOf(UserPermission.CAN_MANAGE_TASKS), emptySet()))
    private val otherCtx = ctx(id = otherEmployeeId)
    private val ctxWithViewAll = ctx(permission = EmployeePermission(emptyList(), setOf(UserPermission.CAN_VIEW_ALL_TASKS), emptySet()))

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
        }
    }

    private suspend fun insertUpload(org: OrgId = orgId): UploadId =
        run {
            val id = Uuid.generateV7()
            TestPostgres.db.sql(
                """
                INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
                VALUES (:id, :orgId, :userId, :key, :name, 'application/pdf', 1024)
                """.trimIndent(),
            )
                .bind("id", id).bind("orgId", org).bind("userId", userId)
                .bind("key", "uploads/$id").bind("name", "file.pdf")
                .execute()
            return id.toUploadId()
        }

    private suspend fun countAttachments(taskId: TaskId): Long =
        run {
            TestPostgres.db
                .sql("SELECT COUNT(*) FROM task_attachments WHERE task_id = :id")
                .bind("id", taskId)
                .firstOrNull { row -> row.asLong(0) } ?: 0L
        }

    private suspend fun taskCompletedAt(taskId: TaskId): String? =
        run {
            TestPostgres.db
                .sql("SELECT COALESCE(completed_at::text, '') AS ca FROM tasks WHERE id = :id")
                .bind("id", taskId)
                .firstOrNull { row -> row.asString("ca") }
                ?.takeIf { it.isNotEmpty() }
        }

    // ─── new() ────────────────────────────────────────────────────────────────

    @Test
    fun `new создаёт задачу в базе данных`() =
        run {
            runTest {
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Тест"), "", null, null, null)
                        }
                    }
                }

                val count =
                    TestPostgres.db
                        .sql("SELECT COUNT(*) FROM tasks")
                        .firstOrNull { row -> row.asLong(0) } ?: 0L
                assertEquals(1L, count)
            }
        }

    @Test
    fun `new создаёт задачу со статусом PENDING без исполнителя и вложений`() =
        runTest {
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Задача"), "Описание", null, null, null)
                        }
                    }
                }

            assertEquals(TaskState.Pending, task.state)
            assertEquals("Задача", task.title)
            assertEquals("Описание", task.description)
            assertEquals(employeeId, task.createdBy)
            assertNull(task.assigneeId)
            assertTrue(task.attachments.isEmpty())
        }

    // ─── complete() / moveTo() ────────────────────────────────────────────────

    @Test
    fun `complete проставляет момент завершения из часов`() =
        runTest {
            val task = newTask()
            assertNull(taskCompletedAt(task.id))

            clock.now = completedAt
            change(task.id) { it.complete() }

            assertEquals(TaskState.Completed(completedAt), loaded(task.id).state)
            assertNotNull(taskCompletedAt(task.id))
        }

    @Test
    fun `complete уже завершённой задачи сохраняет исходный момент`() =
        runTest {
            val task = newTask()
            clock.now = completedAt
            change(task.id) { it.complete() }

            clock.now = completedAt + 1.hours
            change(task.id) { it.complete() }

            assertEquals(TaskState.Completed(completedAt), loaded(task.id).state)
        }

    @Test
    fun `moveTo переоткрывает завершённую задачу и сбрасывает момент завершения`() =
        runTest {
            val task = newTask()
            change(task.id) { it.complete() }
            assertNotNull(taskCompletedAt(task.id))

            change(task.id) { it.moveTo(TaskState.InProgress) }

            assertEquals(TaskState.InProgress, loaded(task.id).state)
            assertNull(taskCompletedAt(task.id))
        }

    @Test
    fun `moveTo без прав на задачу запрещён`() =
        runTest {
            val task = newTask()

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(otherCtx) { tasks.byId(task.id).moveTo(TaskState.Paused).save() }
                    }
                }

            assertEquals("PERMISSION_DENIED", result.code)
        }

    private suspend fun newTask(): Task =
        run {
            TestPostgres.db.transaction {
                context(ctx) { tasks.new(TaskId.new(), testName("Задача"), "", null, null, null) }
            }
        }

    private suspend fun change(
        id: TaskId,
        command: context(EmployeeRequestContext) (Task) -> Task,
    ) {
        TestPostgres.db.transaction {
            context(ctx) { command(tasks.byId(id)).save() }
        }
    }

    private suspend fun loaded(id: TaskId): Task =
        run {
            TestPostgres.db.transaction { context(ctx) { tasks.byId(id) } }
        }

    // ─── attach() / detach() ─────────────────────────────────────────────────

    @Test
    fun `attach добавляет вложение`() =
        runTest {
            val upload = insertUpload()
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Задача"), "", null, null, null)
                        }
                    }
                }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        val updated = context(ctx) { tasks.byId(task.id).attach(upload) }
                        updated.save()
                    }
                }
            }

            assertEquals(1L, countAttachments(task.id))
        }

    @Test
    fun `attach файла другой организации отклоняется`() =
        runTest {
            val foreignOrg = OrgId.new()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, 'Чужая')").bind("id", foreignOrg).execute()
            val upload = insertUpload(foreignOrg)
            val task = TestPostgres.db.transaction { context(ctx) { tasks.new(TaskId.new(), testName("Задача"), "", null, null, null) } }

            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(ctx) { tasks.byId(task.id).attach(upload).save() } }
                }

            assertEquals("UPLOAD_NOT_FOUND", error.code)
            assertEquals(0L, countAttachments(task.id))
        }

    @Test
    fun `attach идемпотентна повторный вызов не дублирует`() =
        runTest {
            val upload = insertUpload()
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Задача"), "", null, null, null)
                        }
                    }
                }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        val withOne = context(ctx) { tasks.byId(task.id).attach(upload) }
                        val withSame = context(ctx) { withOne.attach(upload) }
                        withSame.save()
                    }
                }
            }

            assertEquals(1L, countAttachments(task.id))
        }

    @Test
    fun `detach удаляет вложение`() =
        run {
            runTest {
                val upload1 = insertUpload()
                val upload2 = insertUpload()
                val task =
                    run {
                        TestPostgres.db.transaction {
                            context(ctx) {
                                tasks.new(TaskId.new(), testName("Задача"), "", null, null, null)
                            }
                        }
                    }

                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val withAttachments =
                                context(ctx) {
                                    tasks.byId(task.id).attach(upload1).attach(upload2)
                                }
                            withAttachments.save()
                        }
                    }
                }

                assertEquals(2L, countAttachments(task.id))

                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val updated = context(ctx) { tasks.byId(task.id).detach(upload1) }
                            updated.save()
                        }
                    }
                }

                assertEquals(1L, countAttachments(task.id))

                val remaining =
                    TestPostgres.db
                        .sql("SELECT upload_id::text FROM task_attachments WHERE task_id = :taskId")
                        .bind("taskId", task.id)
                        .list { row -> row.asString(0) }
                        .toSet()
                assertEquals(setOf(upload2.value.toString()), remaining)
            }
        }

    @Test
    fun `параллельные attach в отдельных транзакциях сохраняют все вложения`() =
        runTest {
            val uploads = List(4) { insertUpload() }
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Задача"), "", null, null, null)
                        }
                    }
                }

            val loadedCount = AtomicInteger()
            val allLoaded = CompletableDeferred<Unit>()
            uploads
                .map { upload ->
                    async {
                        TestPostgres.db.transaction {
                            context(ctx) {
                                val loaded = tasks.byId(task.id)
                                if (loadedCount.incrementAndGet() == uploads.size) {
                                    allLoaded.complete(Unit)
                                }
                                allLoaded.await()
                                loaded.attach(upload).save()
                            }
                        }
                    }
                }.awaitAll()

            assertEquals(uploads.size.toLong(), countAttachments(task.id))
        }

    // ─── byIds() ─────────────────────────────────────────────────────────────

    @Test
    fun `byIds возвращает несколько задач`() =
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

            val loaded =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byIds(listOf(id1, id2)) }
                    }
                }

            assertEquals(2, loaded.size)
            assertEquals(setOf(id1, id2), loaded.map { it.id }.toSet())
        }

    @Test
    fun `byIds возвращает ошибку если хотя бы один ID не найден`() =
        runTest {
            val id1 = TaskId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        tasks.new(id1, testName("Задача"), "", null, null, null)
                    }
                }
            }

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byIds(listOf(id1, TaskId.new())) }
                    }
                }

            result
            assertEquals("TASK_NOT_FOUND", result.code)
        }

    // ─── byId() ───────────────────────────────────────────────────────────────

    @Test
    fun `byId возвращает задачу с вложениями`() =
        runTest {
            val upload = insertUpload()
            val taskId = TaskId.new()

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        val task = tasks.new(taskId, testName("Задача"), "", null, null, null)
                        val updated = context(ctx) { task.attach(upload) }
                        updated.save()
                    }
                }
            }

            val loaded =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byId(taskId) }
                    }
                }

            assertEquals(taskId, loaded.id)
            assertEquals(1, loaded.attachments.size)
            assertEquals(upload, loaded.attachments.first())
        }

    @Test
    fun `byId возвращает ошибку для несуществующей задачи`() =
        runTest {
            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byId(TaskId.new()) }
                    }
                }

            result
            assertEquals("TASK_NOT_FOUND", result.code)
        }

    // ─── проверка прав ────────────────────────────────────────────────────────

    @Test
    fun `new и save отклоняют клиента другой организации`() =
        runTest {
            val foreignOrg = OrgId.new()
            val foreignClient = ClientId.new()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, 'Чужая')").bind("id", foreignOrg).execute()
            TestPostgres.db.sql("INSERT INTO clients (id, org_id, name, gender) VALUES (:id, :orgId, 'Чужой', 'MALE'::gender)")
                .bind("id", foreignClient).bind("orgId", foreignOrg).execute()

            val created =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(ctx) { tasks.new(TaskId.new(), testName("Задача"), "", foreignClient, null, null) } }
                }
            assertEquals("CLIENT_NOT_FOUND", created.code)

            val task = TestPostgres.db.transaction { context(ctx) { tasks.new(TaskId.new(), testName("Задача"), "", null, null, null) } }
            val saved =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byId(task.id).withNew(testName("Задача"), "", foreignClient, null, null).save() }
                    }
                }
            assertEquals("CLIENT_NOT_FOUND", saved.code)
            assertNull(TestPostgres.db.transaction { context(ctx) { tasks.byId(task.id) } }.clientId)
            assertEquals(1L, TestPostgres.db.sql("SELECT COUNT(*) FROM tasks").firstOrNull { it.asLong(0) })
        }

    @Test
    fun `withNew разрешает редактировать собственную задачу`() =
        runTest {
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            tasks.new(TaskId.new(), testName("Оригинал"), "", null, null, null)
                        }
                    }
                }

            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        val updated = context(ctx) { tasks.byId(task.id).withNew(testName("Изменено"), "", null, null, null) }
                        updated.save()
                    }
                }
            }

            val loaded =
                run {
                    TestPostgres.db.transaction {
                        context(ctx) { tasks.byId(task.id) }
                    }
                }
            assertEquals("Изменено", loaded.title)
        }

    @Test
    fun `withNew отклоняет редактирование чужой задачи без прав`() =
        runTest {
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(otherCtx) {
                            tasks.new(TaskId.new(), testName("Чужая"), "", null, null, null)
                        }
                    }
                }

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val updated = context(ctx) { tasks.byId(task.id).withNew(testName("Попытка"), "", null, null, null) }
                            updated.save()
                        }
                    }
                }

            result
            assertEquals("PERMISSION_DENIED", result.code)
        }

    @Test
    fun `withNew разрешает редактировать чужую задачу с CAN_MANAGE_TASKS`() =
        runTest {
            val task =
                run {
                    TestPostgres.db.transaction {
                        context(otherCtx) {
                            tasks.new(TaskId.new(), testName("Чужая"), "", null, null, null)
                        }
                    }
                }

            run {
                TestPostgres.db.transaction {
                    context(ctxManage) {
                        val updated =
                            tasks
                                .byId(task.id)
                                .withNew(testName("Менеджер изменил"), "", null, null, null)
                        updated.save()
                    }
                }
            }

            val loaded =
                run {
                    TestPostgres.db.transaction {
                        context(ctxManage) {
                            tasks.byId(task.id)
                        }
                    }
                }
            assertEquals("Менеджер изменил", loaded.title)
        }
}
