package org.athletica.crm.domain.groups

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.employees.Employee
import org.athletica.crm.domain.sessions.ScheduleSync
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction

/** Конкретная реализация [Group] на основе данных из PostgreSQL. */
internal data class DbGroup(
    override val id: GroupId,
    override val branchId: BranchId,
    override val name: String,
    override val disciplines: List<DisciplineId>,
    override val employeeIds: List<EmployeeId>,
    override val shownInWidgets: Boolean,
    private val sync: ScheduleSync,
    private val syncEmployees: Boolean = false,
) : Group {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun save() {
        val updatedRows =
            tr
                .sql("UPDATE groups SET name = :name, shown_in_widgets = :shownInWidgets WHERE id = :id AND org_id = :orgId")
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .bind("name", name)
                .bind("shownInWidgets", shownInWidgets)
                .onViolation("uq_groups_org_name") { CommonDomainError("GROUP_NAME_ALREADY_EXISTS", Messages.GroupNameAlreadyExists.localize()) }
                .execute()

        if (updatedRows == 0L) {
            throw CommonDomainError("GROUP_NOT_FOUND", Messages.GroupNotFound.localize())
        }

        tr
            .sql("DELETE FROM group_disciplines WHERE group_id = :groupId")
            .bind("groupId", id)
            .execute()

        insertDisciplines(id, disciplines)

        tr
            .sql("DELETE FROM group_employees WHERE group_id = :groupId")
            .bind("groupId", id)
            .execute()

        employeeIds.forEach { employeeId ->
            tr
                .sql(
                    "INSERT INTO group_employees (group_id, employee_id) VALUES (:groupId, :employeeId)",
                ).bind("groupId", id)
                .bind("employeeId", employeeId)
                .onViolation("group_employees_employee_id_fkey") { CommonDomainError("EMPLOYEE_NOT_FOUND", Messages.EmployeeNotFound.localize()) }
                .execute()
        }
        if (syncEmployees) {
            sync.sync()
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun withNewDisciplines(disciplines: List<DisciplineId>): Group = copy(disciplines = disciplines)

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun withNewEmployees(employees: List<Employee>): Group {
        employees.forEach { employee ->
            ensure(employee.hasAccessTo(branchId)) { CommonDomainError("EMPLOYEE_NOT_FOUND", Messages.EmployeeNotFound.localize()) }
        }
        return copy(employeeIds = employees.map { it.id }, syncEmployees = true)
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun withNewName(name: NonBlankName): Group = copy(name = name.value)

    override fun withShownInWidgets(shown: Boolean): Group = copy(shownInWidgets = shown)
}

/**
 * Привязывает к группе [groupId] дисциплины [disciplines] организации запроса. Дисциплина другой
 * организации или несуществующая — ошибка `DISCIPLINE_NOT_FOUND`.
 */
context(ctx: EmployeeRequestContext, tr: Transaction)
internal suspend fun insertDisciplines(groupId: GroupId, disciplines: List<DisciplineId>) {
    disciplines.distinct().forEach { disciplineId ->
        val inserted =
            tr
                .sql(
                    """
                    INSERT INTO group_disciplines (group_id, discipline_id)
                    SELECT :groupId, d.id FROM disciplines d WHERE d.id = :disciplineId AND d.org_id = :orgId
                    """.trimIndent(),
                )
                .bind("groupId", groupId)
                .bind("disciplineId", disciplineId)
                .bind("orgId", ctx.orgId)
                .execute()
        ensure(inserted > 0L) { CommonDomainError("DISCIPLINE_NOT_FOUND", Messages.DisciplineNotFound.localize()) }
    }
}
