package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface AttendanceLabelsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun archive(call: RoutingCall, body: AttendanceLabelRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateAttendanceLabelRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, includeArchived: Boolean): AttendanceLabelListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun restore(call: RoutingCall, body: AttendanceLabelRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateAttendanceLabelRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.attendanceLabelsRoutes(api: AttendanceLabelsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/attendance-labels/archive") {
            val authContext = employeeJwt(call)
            val body = call.receive<AttendanceLabelRequest>()
            context(authContext) { api.archive(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/attendance-labels/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateAttendanceLabelRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/attendance-labels/list") {
            val authContext = employeeJwt(call)
            val includeArchived = optParam("includeArchived", call.request.queryParameters["includeArchived"], String::toBooleanStrictOrNull) ?: false
            val result = context(authContext) { api.list(call, includeArchived) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/attendance-labels/restore") {
            val authContext = employeeJwt(call)
            val body = call.receive<AttendanceLabelRequest>()
            context(authContext) { api.restore(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/attendance-labels/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateAttendanceLabelRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
