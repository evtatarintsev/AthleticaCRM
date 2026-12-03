package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import org.athletica.crm.api.generated.HomeApi
import org.athletica.crm.api.generated.models.TodaySessionsResponse
import org.athletica.crm.api.generated.models.UnclosedSessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.home.UnclosedSessionsQuery
import org.athletica.crm.storage.Database
import kotlin.time.Clock

/** Реализация [HomeApi]: занятия сегодня и незакрытые занятия для главной страницы. */
context(db: Database)
fun homeApi(views: ReadViews): HomeApi =
    object : HomeApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun todaySessions(call: RoutingCall): TodaySessionsResponse {
            val today =
                Clock.System
                    .now()
                    .toLocalDateTime(TimeZone.currentSystemDefault())
                    .date
            return db.transaction { views.todaySchedule.sessionsOn(today) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun unclosedSessions(call: RoutingCall, limit: Int): UnclosedSessionsResponse {
            val query = UnclosedSessionsQuery(now = Clock.System.now(), limit = limit.coerceIn(1, 50))
            return db.transaction { views.unclosedSessions.unclosed(query) }
        }
    }
