package org.athletica.crm.read.groups

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toKotlinLocalDate
import kotlinx.datetime.todayIn
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.GroupDetailResponse
import org.athletica.crm.core.DayOfWeek
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.HallId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toBranchId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asUuid
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.uuid.Uuid

/** Тесты read-проекции карточки группы: расписание, дисциплины, тренеры и участники. */
class DbGroupDetailViewTest {
    private val view = DbGroupDetailView()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    private suspend fun insertOrg(name: String = "Test Org"): Uuid =
        run {
            val orgId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", name)
                .execute()
            return orgId
        }

    private suspend fun ensureBranch(orgId: Uuid): Uuid =
        run {
            val existing =
                TestPostgres.db
                    .sql("SELECT id FROM branches WHERE org_id = :orgId LIMIT 1")
                    .bind("orgId", orgId)
                    .firstOrNull { it.asUuid("id") }
            if (existing != null) return existing
            val branchId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO branches (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", branchId).bind("orgId", orgId).bind("name", "Основной")
                .execute()
            return branchId
        }

    private suspend fun insertGroup(orgId: Uuid, name: String): GroupId =
        run {
            val groupId = GroupId.new()
            TestPostgres.db
                .sql("INSERT INTO groups (id, org_id, name, branch_id) VALUES (:id, :orgId, :name, :branchId)")
                .bind("id", groupId).bind("orgId", orgId).bind("name", name)
                .bind("branchId", ensureBranch(orgId))
                .execute()
            return groupId
        }

    private suspend fun insertDiscipline(orgId: Uuid, name: String): DisciplineId =
        run {
            val id = DisciplineId.new()
            TestPostgres.db
                .sql("INSERT INTO disciplines (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", id).bind("orgId", orgId).bind("name", name)
                .execute()
            return id
        }

    private suspend fun linkDiscipline(groupId: GroupId, disciplineId: DisciplineId) {
        TestPostgres.db
            .sql("INSERT INTO group_disciplines (group_id, discipline_id) VALUES (:g, :d)")
            .bind("g", groupId).bind("d", disciplineId)
            .execute()
    }

    private suspend fun insertEmployee(orgId: Uuid, name: String): EmployeeId =
        run {
            val id = EmployeeId.new()
            TestPostgres.db
                .sql(
                    """
                    INSERT INTO employees (id, org_id, name, all_branches_access, joined_at)
                    VALUES (:id, :orgId, :name, true, NOW())
                    """.trimIndent(),
                )
                .bind("id", id).bind("orgId", orgId).bind("name", name)
                .execute()
            return id
        }

    private suspend fun linkEmployee(groupId: GroupId, employeeId: EmployeeId) {
        TestPostgres.db
            .sql("INSERT INTO group_employees (group_id, employee_id) VALUES (:g, :e)")
            .bind("g", groupId).bind("e", employeeId)
            .execute()
    }

    private suspend fun insertHall(orgId: Uuid, name: String): HallId =
        run {
            val id = HallId.new()
            TestPostgres.db
                .sql("INSERT INTO halls (id, org_id, branch_id, name) VALUES (:id, :orgId, :branchId, :name)")
                .bind("id", id).bind("orgId", orgId).bind("branchId", ensureBranch(orgId)).bind("name", name)
                .execute()
            return id
        }

    private suspend fun insertSlot(orgId: Uuid, groupId: GroupId, hallId: HallId) {
        TestPostgres.db
            .sql(
                """
                INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
                VALUES (:orgId, :groupId, 'WEDNESDAY'::day_of_week, '18:00'::time, '19:00'::time, :hallId,
                        daterange(CURRENT_DATE, NULL))
                """.trimIndent(),
            )
            .bind("orgId", orgId).bind("groupId", groupId).bind("hallId", hallId)
            .execute()
    }

    /** Карточка группы [id], запрошенная в филиале [branchId] организации [orgId]. */
    private suspend fun detail(orgId: Uuid, id: GroupId, branchId: Uuid? = null): GroupDetailResponse {
        val context =
            employeeContext(
                lang = Lang.RU,
                userId = UserId.new(),
                orgId = OrgId(orgId),
                branchId = (branchId ?: ensureBranch(orgId)).toBranchId(),
                employeeId = EmployeeId.new(),
                username = "test@example.com",
                clientIp = null,
                currency = Currency.RUB,
                permissions = EmployeePermission(),
            )
        return run {
            TestPostgres.db.transaction {
                context(context, this) { view.byId(id, Clock.System.todayIn(TimeZone.UTC)) }
            }
        }
    }

    private suspend fun succeeding(orgId: Uuid, id: GroupId): GroupDetailResponse = detail(orgId, id)

    @Test
    fun `собирает карточку со всеми связями`() =
        runTest {
            val orgId = insertOrg()
            val groupId = insertGroup(orgId, "Йога")
            val hallId = insertHall(orgId, "Малый зал")
            val yoga = insertDiscipline(orgId, "Йога")
            val anna = insertEmployee(orgId, "Анна")
            linkDiscipline(groupId, yoga)
            linkEmployee(groupId, anna)
            insertSlot(orgId, groupId, hallId)

            val result = succeeding(orgId, groupId)

            assertEquals("Йога", result.name)
            assertEquals(listOf("Йога"), result.disciplines.map { it.name })
            assertEquals(listOf("Анна"), result.employees.map { it.name })

            val slot = result.schedule.single()
            assertEquals(DayOfWeek.WEDNESDAY, slot.dayOfWeek)
            assertEquals(LocalTime(18, 0), slot.startAt)
            assertEquals("Малый зал", slot.hallName)
        }

    @Test
    fun `группа без связей отдаёт пустые коллекции`() =
        runTest {
            val orgId = insertOrg()
            val groupId = insertGroup(orgId, "Пустая")

            val result = succeeding(orgId, groupId)

            assertTrue(result.schedule.isEmpty())
            assertTrue(result.disciplines.isEmpty())
            assertTrue(result.employees.isEmpty())
        }

    @Test
    fun `группа чужой организации не находится`() =
        runTest {
            val orgA = insertOrg("A")
            val orgB = insertOrg("B")
            val foreign = insertGroup(orgB, "Чужая")

            assertFailsWith<AppError> { detail(orgA, foreign) }
        }

    @Test
    fun `группа другого филиала не находится`() =
        runTest {
            val orgId = insertOrg()
            val groupId = insertGroup(orgId, "Йога")
            val second = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO branches (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", second).bind("orgId", orgId).bind("name", "Второй")
                .execute()

            assertEquals("GROUP_NOT_FOUND", assertFailsWith<AppError> { detail(orgId, groupId, second) }.code)
        }

    @Test
    fun `карточка показывает действующую версию слота и дату запланированного изменения`() =
        runTest {
            val orgId = insertOrg()
            val groupId = insertGroup(orgId, "Йога")
            val oldHall = insertHall(orgId, "Старый зал")
            val newHall = insertHall(orgId, "Новый зал")
            val today = java.time.LocalDate.now().toKotlinLocalDate()
            val changeAt = today.plusDays(30)
            insertSlotWithValidity(orgId, groupId, oldHall, today, changeAt)
            insertSlotWithValidity(orgId, groupId, newHall, changeAt, null)

            val result = succeeding(orgId, groupId)

            assertEquals(oldHall, result.schedule.single().hallId)
            assertEquals(changeAt, result.scheduleChangeAt)
        }

    @Test
    fun `группа без запланированных изменений отдаёт пустую дату изменения`() =
        runTest {
            val orgId = insertOrg()
            val groupId = insertGroup(orgId, "Йога")
            insertSlot(orgId, groupId, insertHall(orgId, "Зал"))

            assertNull(succeeding(orgId, groupId).scheduleChangeAt)
        }

    @Test
    fun `отдаёт признак показа в виджетах`() =
        runTest {
            val orgId = insertOrg()
            val shown = insertGroup(orgId, "Взрослые")
            val hidden = insertGroup(orgId, "Тестовая")
            run {
                TestPostgres.db
                    .sql("UPDATE groups SET shown_in_widgets = false WHERE id = :id")
                    .bind("id", hidden)
                    .execute()
            }

            assertTrue(succeeding(orgId, shown).shownInWidgets)
            assertFalse(succeeding(orgId, hidden).shownInWidgets)
        }

    /** Вставляет версию слота «среда 18:00–19:00» с заданным периодом действия. */
    private suspend fun insertSlotWithValidity(
        orgId: Uuid,
        groupId: GroupId,
        hallId: HallId,
        from: kotlinx.datetime.LocalDate,
        to: kotlinx.datetime.LocalDate?,
    ) {
        TestPostgres.db
            .sql(
                """
                INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
                VALUES (:orgId, :groupId, 'WEDNESDAY'::day_of_week, '18:00'::time, '19:00'::time, :hallId,
                        daterange(:from::date, :to::date))
                """.trimIndent(),
            )
            .bind("orgId", orgId).bind("groupId", groupId).bind("hallId", hallId)
            .bind("from", from).bind("to", to)
            .execute()
    }
}

/** Прибавляет [days] дней к дате. */
private fun kotlinx.datetime.LocalDate.plusDays(days: Int): kotlinx.datetime.LocalDate = kotlinx.datetime.LocalDate.fromEpochDays(toEpochDays() + days)
