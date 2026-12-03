package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.*

interface PublicScheduleApi {
    suspend fun scheduleWidget(call: RoutingCall, key: String, from: LocalDate?, to: LocalDate?): PublicScheduleResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.publicScheduleRoutes(api: PublicScheduleApi) {
    get("/api/public/schedule-widget") {
        val key = param("key", call.request.queryParameters["key"], { it })
        val from = optParam("from", call.request.queryParameters["from"], { runCatching { LocalDate.parse(it) }.getOrNull() })
        val to = optParam("to", call.request.queryParameters["to"], { runCatching { LocalDate.parse(it) }.getOrNull() })
        val result = api.scheduleWidget(call, key, from, to)
        call.respond(result)
    }
}
