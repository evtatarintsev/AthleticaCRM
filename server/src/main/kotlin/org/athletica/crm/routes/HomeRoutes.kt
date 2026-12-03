package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.HomeApi
import org.athletica.crm.api.generated.models.TodaySessionsResponse
import org.athletica.crm.api.generated.models.UnclosedSessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.home.UnclosedSessionsQuery
import org.athletica.crm.storage.Database
import kotlin.time.Clock

/** Реализация [HomeApi]: занятия сегодня (по [calendar] организации) и незакрытые занятия для главной страницы. */
context(db: Database, clock: Clock)
fun homeApi(views: ReadViews, calendar: OrgCalendar): HomeApi =
    object : HomeApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun todaySessions(call: RoutingCall): TodaySessionsResponse = db.transaction { views.todaySchedule.sessionsOn(calendar.today()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun unclosedSessions(call: RoutingCall, limit: Int): UnclosedSessionsResponse {
            val query = UnclosedSessionsQuery(now = clock.now(), limit = limit.coerceIn(1, 50))
            return db.transaction { views.unclosedSessions.unclosed(query) }
        }
    }
