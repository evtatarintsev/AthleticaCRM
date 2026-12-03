package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface ClientImportApi {
    context(ctx: EmployeeRequestContext)
    suspend fun commit(call: RoutingCall, body: ClientImportCommitRequest): ClientImportCommitResponse
    context(ctx: EmployeeRequestContext)
    suspend fun parse(call: RoutingCall, body: ClientImportParseRequest): ClientImportParseResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientImportRoutes(api: ClientImportApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/clients/import/commit") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientImportCommitRequest>()
            val result = context(authContext) { api.commit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/import/parse") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientImportParseRequest>()
            val result = context(authContext) { api.parse(call, body) }
            call.respond(result)
        }
    }
}
