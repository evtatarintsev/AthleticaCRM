package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId

interface ClientAppAdminApi {
    context(ctx: EmployeeRequestContext)
    suspend fun bulkInvite(call: RoutingCall, body: ClientAppBulkInviteRequest): ClientAppBulkInviteResponse
    context(ctx: EmployeeRequestContext)
    suspend fun client(call: RoutingCall, clientId: ClientId): ClientAppClientAccessResponse
    context(ctx: EmployeeRequestContext)
    suspend fun disable(call: RoutingCall, body: ClientAppPhoneRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun invite(call: RoutingCall, body: ClientAppClientRequest): ClientAppInviteResponse
    context(ctx: EmployeeRequestContext)
    suspend fun invitePreview(call: RoutingCall, body: ClientAppBulkInviteRequest): ClientAppInvitePreviewResponse
    context(ctx: EmployeeRequestContext)
    suspend fun remind(call: RoutingCall, body: ClientAppPhoneRequest): ClientAppInviteResponse
    context(ctx: EmployeeRequestContext)
    suspend fun setEnabled(call: RoutingCall, body: SetClientAppEnabledRequest): ClientAppSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun settings(call: RoutingCall): ClientAppSettingsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientAppAdminRoutes(api: ClientAppAdminApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/bulk-invite") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientAppBulkInviteRequest>()
            val result = context(authContext) { api.bulkInvite(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/client-app-admin/client") {
            val authContext = employeeJwt(call)
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.client(call, clientId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/disable") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientAppPhoneRequest>()
            context(authContext) { api.disable(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/invite") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientAppClientRequest>()
            val result = context(authContext) { api.invite(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/invite-preview") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientAppBulkInviteRequest>()
            val result = context(authContext) { api.invitePreview(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/remind") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientAppPhoneRequest>()
            val result = context(authContext) { api.remind(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/client-app-admin/set-enabled") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetClientAppEnabledRequest>()
            val result = context(authContext) { api.setEnabled(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/client-app-admin/settings") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.settings(call) }
            call.respond(result)
        }
    }
}
