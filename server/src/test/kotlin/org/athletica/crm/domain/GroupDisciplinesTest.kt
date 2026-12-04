package org.athletica.crm.domain

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.domain.groups.DbGroups
import org.athletica.crm.domain.sessions.DbScheduleSync
import org.athletica.crm.schedule.ScheduleFixture
import org.athletica.crm.systemCalendar
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Тесты дисциплин группы: привязываются только дисциплины своей организации. */
class GroupDisciplinesTest {
    private val groups = DbGroups(DbScheduleSync(systemCalendar()))
    private val fixture = ScheduleFixture()
    private val stranger = ScheduleFixture()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Вставляет дисциплину [name] в организацию [orgFixture]. */
    private suspend fun insertDiscipline(orgFixture: ScheduleFixture, name: String): DisciplineId {
        val id = DisciplineId.new()
        TestPostgres.db
            .sql("INSERT INTO disciplines (id, org_id, name) VALUES (:id, :orgId, :name)")
            .bind("id", id)
            .bind("orgId", orgFixture.orgId)
            .bind("name", name)
            .execute()
        return id
    }

    @Test
    fun `дисциплина другой организации не привязывается ни при создании, ни при правке`() =
        runTest {
            fixture.setUp()
            stranger.setUp("Чужая")
            val own = insertDiscipline(fixture, "Йога")
            val foreign = insertDiscipline(stranger, "Бокс")
            val groupId = GroupId.new()

            val onCreate =
                assertFailsWith<CommonDomainError> {
                    fixture.inContext { groups.new(GroupId.new(), testName("Чужая"), listOf(foreign), emptyList()) }
                }
            assertEquals("DISCIPLINE_NOT_FOUND", onCreate.code)

            fixture.inContext { groups.new(groupId, testName("Своя"), listOf(own, own), emptyList()) }
            val onEdit =
                assertFailsWith<CommonDomainError> {
                    fixture.inContext { groups.byId(groupId).withNewDisciplines(listOf(foreign)).save() }
                }
            assertEquals("DISCIPLINE_NOT_FOUND", onEdit.code)
            assertEquals(listOf(own), fixture.inContext { groups.byId(groupId).disciplines })
        }
}
