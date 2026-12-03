package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface OrgApi {
    context(ctx: EmployeeRequestContext)
    suspend fun attendanceControl(call: RoutingCall): AttendanceControlSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun attendanceControlUpdate(call: RoutingCall, body: UpdateAttendanceControlSettingsRequest): AttendanceControlSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun clientCard(call: RoutingCall): ClientCardSectionsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun clientCardUpdate(call: RoutingCall, body: UpdateClientCardSectionsRequest): ClientCardSectionsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificates(call: RoutingCall): MedicalCertificateSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificatesUpdate(call: RoutingCall, body: UpdateMedicalCertificateSettingsRequest): MedicalCertificateSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun settings(call: RoutingCall): OrgSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun settingsUpdate(call: RoutingCall, body: UpdateOrgSettingsRequest): OrgSettingsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.orgRoutes(api: OrgApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/org/attendance-control") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.attendanceControl(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/org/attendance-control/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateAttendanceControlSettingsRequest>()
            val result = context(authContext) { api.attendanceControlUpdate(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/org/client-card") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.clientCard(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/org/client-card/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateClientCardSectionsRequest>()
            val result = context(authContext) { api.clientCardUpdate(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/org/medical-certificates") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.medicalCertificates(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/org/medical-certificates/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateMedicalCertificateSettingsRequest>()
            val result = context(authContext) { api.medicalCertificatesUpdate(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/org/settings") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.settings(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/org/settings/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateOrgSettingsRequest>()
            val result = context(authContext) { api.settingsUpdate(call, body) }
            call.respond(result)
        }
    }
}
