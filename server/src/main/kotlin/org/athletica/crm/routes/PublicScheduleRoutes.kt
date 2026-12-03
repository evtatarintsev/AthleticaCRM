package org.athletica.crm.routes

import io.ktor.http.HttpHeaders
import io.ktor.server.response.header
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.get
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.PublicScheduleApi
import org.athletica.crm.api.generated.models.PublicScheduleResponse
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.widgets.PublicScheduleQuery
import org.athletica.crm.storage.Database
import kotlin.time.Clock

/**
 * Реализация [PublicScheduleApi]: публичное расписание виджета для страницы на сайте клуба; открывается
 * посетителем без входа в CRM. Ответ кэшируется на минуту.
 */
context(db: Database)
fun publicScheduleApi(views: ReadViews): PublicScheduleApi =
    object : PublicScheduleApi {
        override suspend fun scheduleWidget(
            call: RoutingCall,
            key: String,
            from: LocalDate?,
            to: LocalDate?,
        ): PublicScheduleResponse {
            val query = PublicScheduleQuery(key, from, to, Clock.System.now(), call.langFromRequest())
            val schedule = db.transaction { views.publicSchedule.schedule(query) }
            call.response.header(HttpHeaders.CacheControl, "public, max-age=60")
            return schedule
        }
    }
