package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientId

interface MessagingApi {
    context(ctx: EmployeeRequestContext)
    suspend fun channels(call: RoutingCall, clientId: ClientId): ClientChannelsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun conversation(call: RoutingCall, clientId: ClientId): ConversationResponse
    context(ctx: EmployeeRequestContext)
    suspend fun conversationRead(call: RoutingCall, body: MarkConversationReadRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun inboxCounter(call: RoutingCall): InboxCounterResponse
    context(ctx: EmployeeRequestContext)
    suspend fun inboxList(call: RoutingCall, filter: InboxFilterSchema, limit: Int, offset: Int): InboxListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun send(call: RoutingCall, body: SendMessageRequest): ConversationResponse
    context(ctx: EmployeeRequestContext)
    suspend fun triageAssign(call: RoutingCall, body: AssignChatRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun triageChat(call: RoutingCall, integrationId: ChannelIntegrationId, address: String): TriageChatMessagesResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.messagingRoutes(api: MessagingApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/messaging/channels") {
            val authContext = employeeJwt(call)
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.channels(call, clientId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/messaging/conversation") {
            val authContext = employeeJwt(call)
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.conversation(call, clientId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/messaging/conversation/read") {
            val authContext = employeeJwt(call)
            val body = call.receive<MarkConversationReadRequest>()
            context(authContext) { api.conversationRead(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/messaging/inbox/counter") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.inboxCounter(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/messaging/inbox/list") {
            val authContext = employeeJwt(call)
            val filter = optParam("filter", call.request.queryParameters["filter"], { decodeJson<InboxFilterSchema>(it) }) ?: InboxFilterSchema.ALL
            val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull) ?: 50
            val offset = optParam("offset", call.request.queryParameters["offset"], String::toIntOrNull) ?: 0
            val result = context(authContext) { api.inboxList(call, filter, limit, offset) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/messaging/send") {
            val authContext = employeeJwt(call)
            val body = call.receive<SendMessageRequest>()
            val result = context(authContext) { api.send(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/messaging/triage/assign") {
            val authContext = employeeJwt(call)
            val body = call.receive<AssignChatRequest>()
            context(authContext) { api.triageAssign(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/messaging/triage/chat") {
            val authContext = employeeJwt(call)
            val integrationId = param("integrationId", call.request.queryParameters["integrationId"], { decodeJson<ChannelIntegrationId>(it) })
            val address = param("address", call.request.queryParameters["address"], { it })
            val result = context(authContext) { api.triageChat(call, integrationId, address) }
            call.respond(result)
        }
    }
}
