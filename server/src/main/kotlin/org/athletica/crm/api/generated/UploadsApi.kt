package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.UploadId

interface UploadsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun upload(call: RoutingCall): UploadResponse
    context(ctx: EmployeeRequestContext)
    suspend fun info(call: RoutingCall, id: UploadId): UploadResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.uploadsRoutes(api: UploadsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/upload") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.upload(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/upload/info") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { decodeJson<UploadId>(it) })
            val result = context(authContext) { api.info(call, id) }
            call.respond(result)
        }
    }
}
