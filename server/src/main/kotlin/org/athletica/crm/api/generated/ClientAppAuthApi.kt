package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.ClientAccountContext

interface ClientAppAuthApi {
    context(ctx: ClientAccountContext)
    suspend fun accountDelete(call: RoutingCall)
    suspend fun login(call: RoutingCall, body: ClientAppLoginRequest)
    context(ctx: ClientAccountContext)
    suspend fun logout(call: RoutingCall)
    suspend fun mobileLogin(call: RoutingCall, body: ClientAppLoginRequest): ClientAppTokensResponse
    suspend fun mobileRefresh(call: RoutingCall, body: ClientAppRefreshRequest): ClientAppTokensResponse
    suspend fun refresh(call: RoutingCall)
    suspend fun requestCall(call: RoutingCall, body: ClientAppRequestCallRequest): ClientAppRequestCallResponse
    suspend fun requestCode(call: RoutingCall, body: ClientAppRequestCodeRequest): ClientAppRequestCodeResponse
    context(ctx: ClientAccountContext)
    suspend fun sessions(call: RoutingCall): ClientAppSessionsResponse
    context(ctx: ClientAccountContext)
    suspend fun sessionsTerminate(call: RoutingCall, body: ClientAppTerminateSessionRequest)
    context(ctx: ClientAccountContext)
    suspend fun sessionsTerminateOthers(call: RoutingCall)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientAppAuthRoutes(api: ClientAppAuthApi, clientJwt: suspend (RoutingCall) -> ClientAccountContext) {
    authenticate("ClientJwt") {
        post("/api/client-app/account/delete") {
            val authContext = clientJwt(call)
            context(authContext) { api.accountDelete(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    post("/api/client-app/auth/login") {
        val body = call.receive<ClientAppLoginRequest>()
        api.login(call, body)
        call.respond(HttpStatusCode.OK, Unit)
    }
    authenticate("ClientJwt") {
        post("/api/client-app/auth/logout") {
            val authContext = clientJwt(call)
            context(authContext) { api.logout(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    post("/api/client-app/auth/mobile/login") {
        val body = call.receive<ClientAppLoginRequest>()
        val result = api.mobileLogin(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/mobile/refresh") {
        val body = call.receive<ClientAppRefreshRequest>()
        val result = api.mobileRefresh(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/refresh") {
        api.refresh(call)
        call.respond(HttpStatusCode.OK, Unit)
    }
    post("/api/client-app/auth/request-call") {
        val body = call.receive<ClientAppRequestCallRequest>()
        val result = api.requestCall(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/request-code") {
        val body = call.receive<ClientAppRequestCodeRequest>()
        val result = api.requestCode(call, body)
        call.respond(result)
    }
    authenticate("ClientJwt") {
        get("/api/client-app/sessions") {
            val authContext = clientJwt(call)
            val result = context(authContext) { api.sessions(call) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/sessions/terminate") {
            val authContext = clientJwt(call)
            val body = call.receive<ClientAppTerminateSessionRequest>()
            context(authContext) { api.sessionsTerminate(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/sessions/terminate-others") {
            val authContext = clientJwt(call)
            context(authContext) { api.sessionsTerminateOthers(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
