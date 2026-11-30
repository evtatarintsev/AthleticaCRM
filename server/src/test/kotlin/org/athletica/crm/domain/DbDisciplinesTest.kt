package org.athletica.crm.domain

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.discipline.DbDisciplines
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class DbDisciplinesTest {
    private val orgId = OrgId.new()
    private val otherOrgId = OrgId.new()
    private val employeeId = EmployeeId.new()
    private val otherEmployeeId = EmployeeId.new()

    private val ctx = employeeContext(lang = Lang.EN, orgId = orgId, currency = Currency.RUB, userId = UserId.new(), branchId = BranchId.new(), employeeId = employeeId, username = "user@example.com", clientIp = "127.0.0.1", permissions = EmployeePermission())
    private val otherCtx = employeeContext(lang = Lang.EN, orgId = otherOrgId, currency = Currency.RUB, userId = UserId.new(), branchId = BranchId.new(), employeeId = otherEmployeeId, username = "user@example.com", clientIp = "127.0.0.1", permissions = EmployeePermission())

    private lateinit var disciplines: DbDisciplines

    @Before
    fun setUp() {
        TestPostgres.truncate()
        disciplines = DbDisciplines()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", "Org 1").execute()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", otherOrgId).bind("name", "Org 2").execute()
        }
    }

    // ─── list ─────────────────────────────────────────────────────────────────

    @Test
    fun `list возвращает пустой список если дисциплин нет`() =
        runTest {
            val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
            assertTrue(list.isEmpty())
        }

    @Test
    fun `list возвращает только дисциплины своей организации`() =
        runTest {
            TestPostgres.db.transaction { context(ctx) { disciplines.new(DisciplineId.new(), testName("Теннис")).save() } }
            TestPostgres.db.transaction { context(otherCtx) { disciplines.new(DisciplineId.new(), testName("Волейбол")).save() } }

            val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
            assertEquals(1, list.size)
            assertEquals("Теннис", list.first().name)
        }

    @Test
    fun `list возвращает дисциплины отсортированные по имени`() =
        runTest {
            TestPostgres.db.transaction {
                context(ctx) {
                    disciplines.new(DisciplineId.new(), testName("Хоккей")).save()
                    disciplines.new(DisciplineId.new(), testName("Бокс")).save()
                    disciplines.new(DisciplineId.new(), testName("Плавание")).save()
                }
            }
            val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
            assertEquals(listOf("Бокс", "Плавание", "Хоккей"), list.map { it.name })
        }

    // ─── new + save ─────────────────────────────────────────────────────────────

    @Test
    fun `save добавляет новую дисциплину`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction { context(ctx) { disciplines.new(id, testName("Футбол")).save() } }
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertEquals(1, list.size)
                assertEquals(id, list.first().id)
                assertEquals("Футбол", list.first().name)
            }
        }

    @Test
    fun `save возвращает ошибку при дублировании имени в той же организации`() =
        runTest {
            run {
                TestPostgres.db.transaction { context(ctx) { disciplines.new(DisciplineId.new(), testName("Хоккей")).save() } }
            }

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(ctx) { disciplines.new(DisciplineId.new(), testName("Хоккей")).save() } }
                }
            assertEquals("DISCIPLINE_ALREADY_EXISTS", result.code)
        }

    @Test
    fun `save допускает одинаковое имя в разных организациях`() =
        runTest {
            TestPostgres.db.transaction { context(ctx) { disciplines.new(DisciplineId.new(), testName("Баскетбол")).save() } }
            TestPostgres.db.transaction { context(otherCtx) { disciplines.new(DisciplineId.new(), testName("Баскетбол")).save() } }
        }

    // ─── byId + withNew + save ─────────────────────────────────────────────────

    @Test
    fun `withNew + save изменяет название дисциплины`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction { context(ctx) { disciplines.new(id, testName("Старое название")).save() } }
                TestPostgres.db.transaction { context(ctx) { disciplines.byId(id).withNew(testName("Новое название")).save() } }
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertEquals("Новое название", list.first().name)
            }
        }

    @Test
    fun `byId возвращает DISCIPLINE_NOT_FOUND для неизвестного id`() =
        runTest {
            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(ctx) { disciplines.byId(DisciplineId.new()).withNew(testName("Что угодно")).save() } }
                }
            assertEquals("DISCIPLINE_NOT_FOUND", result.code)
        }

    @Test
    fun `save возвращает ошибку при конфликте имени с существующей дисциплиной`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        disciplines.new(id, testName("Бег")).save()
                        disciplines.new(DisciplineId.new(), testName("Прыжки")).save()
                    }
                }
            }

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(ctx) { disciplines.byId(id).withNew(testName("Прыжки")).save() } }
                }
            assertEquals("DISCIPLINE_ALREADY_EXISTS", result.code)
        }

    @Test
    fun `byId не находит дисциплины другой организации`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction { context(ctx) { disciplines.new(id, testName("Гимнастика")).save() } }
            }

            val updateResult =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(otherCtx) { disciplines.byId(id).withNew(testName("Другое")).save() } }
                }
            updateResult

            run {
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertEquals("Гимнастика", list.first().name)
            }
        }

    // ─── delete ───────────────────────────────────────────────────────────────

    @Test
    fun `delete удаляет дисциплину`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        disciplines.new(id, testName("Фехтование")).save()
                        disciplines.byIds(listOf(id)).forEach { it.delete() }
                    }
                }
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertTrue(list.isEmpty())
            }
        }

    @Test
    fun `delete с пустым списком не меняет данные`() =
        runTest {
            TestPostgres.db.transaction {
                context(ctx) {
                    disciplines.new(DisciplineId.new(), testName("Самбо")).save()
                    disciplines.byIds(emptyList()).forEach { it.delete() }
                }
            }
            val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
            assertEquals(1, list.size)
        }

    @Test
    fun `delete удаляет несколько дисциплин за раз`() =
        runTest {
            val id1 = DisciplineId.new()
            val id2 = DisciplineId.new()
            val id3 = DisciplineId.new()
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        disciplines.new(id1, testName("Дзюдо")).save()
                        disciplines.new(id2, testName("Карате")).save()
                        disciplines.new(id3, testName("Айкидо")).save()
                        disciplines.byIds(listOf(id1, id2)).forEach { it.delete() }
                    }
                }
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertEquals(listOf("Айкидо"), list.map { it.name })
            }
        }

    @Test
    fun `delete не трогает дисциплину из другой организации`() =
        runTest {
            val id = DisciplineId.new()
            run {
                TestPostgres.db.transaction { context(ctx) { disciplines.new(id, testName("Лыжи")).save() } }
            }

            val deleteResult =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction { context(otherCtx) { disciplines.byIds(listOf(id)).forEach { it.delete() } } }
                }
            deleteResult

            run {
                val list = TestPostgres.db.transaction { context(ctx) { disciplines.list() } }
                assertEquals(1, list.size)
            }
        }
}
