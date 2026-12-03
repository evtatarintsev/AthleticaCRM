package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface NotificationsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, isRead: Boolean?): NotificationsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun markAllRead(call: RoutingCall)
    context(ctx: EmployeeRequestContext)
    suspend fun markAsRead(call: RoutingCall, body: MarkNotificationsReadRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.notificationsRoutes(api: NotificationsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/notifications") {
            val isRead = optParam("isRead", call.request.queryParameters["isRead"], String::toBooleanStrictOrNull)
            val result = context(employeeJwt(call)) { api.list(call, isRead) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/notifications/mark-all-read") {
            context(employeeJwt(call)) { api.markAllRead(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/notifications/mark-as-read") {
            val body = call.receive<MarkNotificationsReadRequest>()
            context(employeeJwt(call)) { api.markAsRead(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
