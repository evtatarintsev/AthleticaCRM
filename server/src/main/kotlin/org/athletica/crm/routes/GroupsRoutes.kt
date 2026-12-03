package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.GroupsApi
import org.athletica.crm.api.generated.models.EditGroupRequest
import org.athletica.crm.api.generated.models.GroupCreateRequest
import org.athletica.crm.api.generated.models.GroupDetailResponse
import org.athletica.crm.api.generated.models.GroupListRequest
import org.athletica.crm.api.generated.models.GroupListResponse
import org.athletica.crm.api.generated.models.GroupRosterResponse
import org.athletica.crm.api.generated.models.GroupSelectItem
import org.athletica.crm.api.generated.models.GroupSessionsResponse
import org.athletica.crm.api.generated.models.SetGroupDisciplinesRequest
import org.athletica.crm.api.generated.models.SetGroupEmployeesRequest
import org.athletica.crm.api.generated.models.SetGroupScheduleRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.groups.GroupSchedule
import org.athletica.crm.domain.groups.Groups
import org.athletica.crm.domain.groups.NewSlot
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.groups.GroupListQuery
import org.athletica.crm.read.groups.GroupRosterQuery
import org.athletica.crm.read.groups.GroupSessionsQuery
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.groups.setGroupSchedule
import kotlin.time.Clock
import org.athletica.crm.api.generated.models.ScheduleSlot as ScheduleSlotSchema

/** Реализация [GroupsApi]: группы — список, карточка, занятия, состав, расписание, дисциплины и тренеры; «сегодня» — из [calendar]. */
context(db: Database, clock: Clock)
fun groupsApi(
    groups: Groups,
    employees: Employees,
    schedule: GroupSchedule,
    notifications: Notifications,
    views: ReadViews,
    calendar: OrgCalendar,
): GroupsApi =
    object : GroupsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: GroupListRequest): GroupListResponse = db.transaction { views.groupList.list(body.toQuery(calendar.today())) }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, id: GroupId): GroupDetailResponse = db.transaction { views.groupDetail.byId(id, calendar.today()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessions(
            call: RoutingCall,
            groupId: GroupId,
            from: LocalDate,
            to: LocalDate,
        ): GroupSessionsResponse {
            checkSchedulePeriod(from, to)
            val query = GroupSessionsQuery(groupId = groupId, from = from, to = to, now = clock.now())
            return db.transaction { views.groupSessions.list(query) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun roster(call: RoutingCall, groupId: GroupId): GroupRosterResponse {
            val query = GroupRosterQuery(groupId = groupId, now = clock.now())
            return db.transaction { views.groupRoster.list(query) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun listForSelect(call: RoutingCall): List<GroupSelectItem> = db.transaction { views.groupList.forSelect() }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: GroupCreateRequest): GroupDetailResponse =
            db.transaction {
                val group =
                    groups.new(
                        body.id,
                        body.name,
                        body.disciplineIds,
                        employees.byIds(body.employeeIds),
                        body.shownInWidgets,
                    )
                views.groupDetail.byId(group.id, calendar.today())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun edit(call: RoutingCall, body: EditGroupRequest): GroupDetailResponse =
            db.transaction {
                groups
                    .byId(body.id)
                    .withNew(
                        body.name,
                        body.disciplineIds,
                        employees.byIds(body.employeeIds),
                    ).withShownInWidgets(body.shownInWidgets)
                    .save()
                views.groupDetail.byId(body.id, calendar.today())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun setSchedule(call: RoutingCall, body: SetGroupScheduleRequest): GroupDetailResponse =
            db.transaction {
                setGroupSchedule(
                    schedule,
                    groups,
                    employees,
                    notifications,
                    body.groupId,
                    body.effectiveFrom,
                    body.slots.map { it.toNewSlot() },
                )
                views.groupDetail.byId(body.groupId, calendar.today())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun setDisciplines(call: RoutingCall, body: SetGroupDisciplinesRequest) {
            db.transaction {
                groups
                    .byId(body.groupId)
                    .withNewDisciplines(body.disciplineIds)
                    .save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun setEmployees(call: RoutingCall, body: SetGroupEmployeesRequest) {
            db.transaction {
                groups
                    .byId(body.groupId)
                    .withNewEmployees(employees.byIds(body.employeeIds))
                    .save()
            }
        }
    }

/** Преобразует запрос списка групп в параметры выборки на дату [today]. */
private fun GroupListRequest.toQuery(today: LocalDate) =
    GroupListQuery(
        nameQuery = name,
        disciplineIds = disciplineIds,
        employeeIds = employeeIds,
        today = today,
    )

/** Преобразует слот из запроса в доменное правило расписания; период действия задаёт домен. */
fun ScheduleSlotSchema.toNewSlot() = NewSlot(dayOfWeek, startAt, endAt, hallId)
