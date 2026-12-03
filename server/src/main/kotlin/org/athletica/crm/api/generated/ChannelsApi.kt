package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface ChannelsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateChannelIntegrationRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteChannelIntegrationRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): ChannelListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun setEnabled(call: RoutingCall, body: SetChannelEnabledRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateChannelIntegrationRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.channelsRoutes(api: ChannelsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/channels/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateChannelIntegrationRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/channels/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteChannelIntegrationRequest>()
            context(authContext) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/channels/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/channels/set-enabled") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetChannelEnabledRequest>()
            context(authContext) { api.setEnabled(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/channels/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateChannelIntegrationRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
