package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ScheduleWidgetId

interface ScheduleWidgetsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateScheduleWidgetRequest): ScheduleWidgetDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: ScheduleWidgetIdRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, id: ScheduleWidgetId): ScheduleWidgetDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun edit(call: RoutingCall, body: EditScheduleWidgetRequest): ScheduleWidgetDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): ScheduleWidgetListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun regenerateKey(call: RoutingCall, body: ScheduleWidgetIdRequest): ScheduleWidgetDetailResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.scheduleWidgetsRoutes(api: ScheduleWidgetsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/schedule-widgets/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateScheduleWidgetRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/schedule-widgets/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<ScheduleWidgetIdRequest>()
            context(authContext) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/schedule-widgets/detail") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { decodeJson<ScheduleWidgetId>(it) })
            val result = context(authContext) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/schedule-widgets/edit") {
            val authContext = employeeJwt(call)
            val body = call.receive<EditScheduleWidgetRequest>()
            val result = context(authContext) { api.edit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/schedule-widgets/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/schedule-widgets/regenerate-key") {
            val authContext = employeeJwt(call)
            val body = call.receive<ScheduleWidgetIdRequest>()
            val result = context(authContext) { api.regenerateKey(call, body) }
            call.respond(result)
        }
    }
}
