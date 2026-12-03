package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId

interface ClientNotesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun add(call: RoutingCall, body: AddClientNoteRequest): ClientNotesListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteClientNoteRequest): ClientNotesListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun edit(call: RoutingCall, body: EditClientNoteRequest): ClientNotesListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, clientId: ClientId): ClientNotesListResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientNotesRoutes(api: ClientNotesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/clients/notes/add") {
            val authContext = employeeJwt(call)
            val body = call.receive<AddClientNoteRequest>()
            val result = context(authContext) { api.add(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/notes/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteClientNoteRequest>()
            val result = context(authContext) { api.delete(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/notes/edit") {
            val authContext = employeeJwt(call)
            val body = call.receive<EditClientNoteRequest>()
            val result = context(authContext) { api.edit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/clients/notes/list") {
            val authContext = employeeJwt(call)
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.list(call, clientId) }
            call.respond(result)
        }
    }
}
