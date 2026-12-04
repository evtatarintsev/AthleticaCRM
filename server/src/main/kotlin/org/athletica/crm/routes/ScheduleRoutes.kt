package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import kotlinx.datetime.daysUntil
import org.athletica.crm.api.generated.ScheduleApi
import org.athletica.crm.api.generated.models.ScheduleListRequest
import org.athletica.crm.api.generated.models.ScheduleListResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.schedule.ScheduleQuery
import org.athletica.crm.storage.Database

/** Предельная длина периода запроса расписания в днях, включая обе границы. */
internal const val MAX_SCHEDULE_PERIOD_DAYS = 62

/** Реализация [ScheduleApi]: страница «Расписание». */
context(db: Database)
fun scheduleApi(views: ReadViews): ScheduleApi =
    object : ScheduleApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: ScheduleListRequest): ScheduleListResponse {
            val query = body.toQuery()
            return db.transaction { views.schedule.list(query) }
        }
    }

/**
 * Преобразует запрос расписания в параметры выборки: проверяет границы периода
 * и превращает пустые списки фильтров в `null`.
 */
context(ctx: RequestContext)
internal fun ScheduleListRequest.toQuery(): ScheduleQuery {
    checkSchedulePeriod(from, to)
    return ScheduleQuery(
        from = from,
        to = to,
        hallIds = hallIds.takeIf { it.isNotEmpty() },
        disciplineIds = disciplineIds.takeIf { it.isNotEmpty() },
        employeeIds = employeeIds.takeIf { it.isNotEmpty() },
        groupIds = groupIds.takeIf { it.isNotEmpty() },
    )
}

/**
 * Проверяет период занятий с [from] по [to] включительно: начало не позже окончания
 * и длина не больше [MAX_SCHEDULE_PERIOD_DAYS].
 */
context(ctx: RequestContext)
internal fun checkSchedulePeriod(
    from: LocalDate,
    to: LocalDate,
) {
    if (to < from) {
        throw CommonDomainError("INVALID_SCHEDULE_PERIOD", Messages.InvalidSchedulePeriod.localize())
    }
    if (from.daysUntil(to) + 1 > MAX_SCHEDULE_PERIOD_DAYS) {
        throw CommonDomainError("SCHEDULE_PERIOD_TOO_LONG", Messages.SchedulePeriodTooLong.localize(MAX_SCHEDULE_PERIOD_DAYS))
    }
}
