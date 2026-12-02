package org.athletica.crm.routes

import org.athletica.crm.api.generated.models.EditGroupRequest
import org.athletica.crm.api.generated.models.GroupCreateRequest
import org.athletica.crm.api.generated.models.GroupDetailRequest
import org.athletica.crm.api.generated.models.GroupDetailResponse
import org.athletica.crm.api.generated.models.GroupListRequest
import org.athletica.crm.api.generated.models.GroupListResponse
import org.athletica.crm.api.generated.models.GroupRosterRequest
import org.athletica.crm.api.generated.models.GroupRosterResponse
import org.athletica.crm.api.generated.models.GroupSelectItem
import org.athletica.crm.api.generated.models.GroupSessionsRequest
import org.athletica.crm.api.generated.models.GroupSessionsResponse
import org.athletica.crm.api.generated.models.SetGroupDisciplinesRequest
import org.athletica.crm.api.generated.models.SetGroupEmployeesRequest
import org.athletica.crm.api.generated.models.SetGroupScheduleRequest
import org.athletica.crm.core.RequestContext
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.groups.GroupSchedule
import org.athletica.crm.domain.groups.Groups
import org.athletica.crm.domain.groups.NewSlot
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.groups.GroupListQuery
import org.athletica.crm.read.groups.GroupRosterQuery
import org.athletica.crm.read.groups.GroupSessionsQuery
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.groups.setGroupSchedule
import kotlin.time.Clock
import org.athletica.crm.api.generated.models.ScheduleSlot as ScheduleSlotSchema

/**
 * Регистрирует маршруты для работы с группами.
 * Требует контекстного параметра [Database].
 */
context(db: Database)
fun RouteWithContext.groupsRoutes(
    groups: Groups,
    employees: Employees,
    schedule: GroupSchedule,
    notifications: Notifications,
    views: ReadViews,
) {
    route("/groups") {
        post<GroupListRequest, GroupListResponse>("/list") { request ->
            db.transaction {
                views.groupList.list(request.toQuery())
            }
        }

        get<GroupDetailRequest, GroupDetailResponse>("/detail") { request ->
            db.transaction {
                views.groupDetail.byId(request.id)
            }
        }

        get<GroupSessionsRequest, GroupSessionsResponse>("/sessions") { request ->
            val query = request.toQuery()
            db.transaction {
                views.groupSessions.list(query)
            }
        }

        get<GroupRosterRequest, GroupRosterResponse>("/roster") { request ->
            val query = GroupRosterQuery(groupId = request.groupId, now = Clock.System.now())
            db.transaction {
                views.groupRoster.list(query)
            }
        }

        get<Unit, List<GroupSelectItem>>("/list-for-select") {
            db.transaction {
                views.groupList.forSelect()
            }
        }

        post<GroupCreateRequest, GroupDetailResponse>("/create") { request ->
            db.transaction {
                val group =
                    groups.new(
                        request.id,
                        request.name,
                        request.disciplineIds,
                        employees.byIds(request.employeeIds),
                        request.shownInWidgets,
                    )
                views.groupDetail.byId(group.id)
            }
        }

        post<EditGroupRequest, GroupDetailResponse>("/edit") { request ->
            db.transaction {
                groups
                    .byId(request.id)
                    .withNew(
                        request.name,
                        request.disciplineIds,
                        employees.byIds(request.employeeIds),
                    )
                    .withShownInWidgets(request.shownInWidgets)
                    .save()
                views.groupDetail.byId(request.id)
            }
        }

        post<SetGroupScheduleRequest, GroupDetailResponse>("/set-schedule") { request ->
            db.transaction {
                setGroupSchedule(
                    schedule,
                    groups,
                    employees,
                    notifications,
                    request.groupId,
                    request.effectiveFrom,
                    request.slots.map { it.toNewSlot() },
                )
                views.groupDetail.byId(request.groupId)
            }
        }

        post<SetGroupDisciplinesRequest, Unit>("/set-disciplines") { request ->
            db.transaction {
                groups
                    .byId(request.groupId)
                    .withNewDisciplines(request.disciplineIds)
                    .save()
            }
        }

        post<SetGroupEmployeesRequest, Unit>("/set-employees") { request ->
            db.transaction {
                groups
                    .byId(request.groupId)
                    .withNewEmployees(employees.byIds(request.employeeIds))
                    .save()
            }
        }
    }
}

/** Преобразует запрос списка групп в параметры выборки. */
private fun GroupListRequest.toQuery() =
    GroupListQuery(
        nameQuery = name,
        disciplineIds = disciplineIds,
        employeeIds = employeeIds,
    )

/** Преобразует слот из запроса в доменное правило расписания; период действия задаёт домен. */
fun ScheduleSlotSchema.toNewSlot() = NewSlot(dayOfWeek, startAt, endAt, hallId)

/** Преобразует запрос занятий группы в параметры выборки, проверив границы периода. */
context(ctx: RequestContext)
private fun GroupSessionsRequest.toQuery(): GroupSessionsQuery {
    checkSchedulePeriod(from, to)
    return GroupSessionsQuery(groupId = groupId, from = from, to = to)
}
