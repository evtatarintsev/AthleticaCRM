package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface ReportsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun table(call: RoutingCall, body: ReportFilter): ReportsTableResponse
    context(ctx: EmployeeRequestContext)
    suspend fun tableExport(call: RoutingCall, body: ReportsTableExportRequest): ByteArray
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.reportsRoutes(api: ReportsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/reports/table") {
            val authContext = employeeJwt(call)
            val body = call.receive<ReportFilter>()
            val result = context(authContext) { api.table(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/reports/table/export") {
            val authContext = employeeJwt(call)
            val body = call.receive<ReportsTableExportRequest>()
            val result = context(authContext) { api.tableExport(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
}
