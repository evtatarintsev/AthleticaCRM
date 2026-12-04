package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface AssistantApi {
    context(ctx: EmployeeRequestContext)
    suspend fun dialogsCreate(call: RoutingCall): AssistantDialogResponse
    context(ctx: EmployeeRequestContext)
    suspend fun dialogsCurrent(call: RoutingCall): AssistantDialogResponse
    context(ctx: EmployeeRequestContext)
    suspend fun draftsConfirm(call: RoutingCall, body: AssistantConfirmRequest): AssistantConfirmResponse
    context(ctx: EmployeeRequestContext)
    suspend fun importsConfirm(call: RoutingCall, body: AssistantImportConfirmRequest): AssistantImportConfirmResponse
    context(ctx: EmployeeRequestContext)
    suspend fun messagesSend(call: RoutingCall, body: AssistantSendRequest): AssistantDialogResponse
    context(ctx: EmployeeRequestContext)
    suspend fun settings(call: RoutingCall): AssistantSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun settingsUpdate(call: RoutingCall, body: AssistantSettingsRequest): AssistantSettingsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun status(call: RoutingCall): AssistantStatusResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.assistantRoutes(api: AssistantApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/assistant/dialogs/create") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.dialogsCreate(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/assistant/dialogs/current") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.dialogsCurrent(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/assistant/drafts/confirm") {
            val authContext = employeeJwt(call)
            val body = call.receive<AssistantConfirmRequest>()
            val result = context(authContext) { api.draftsConfirm(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/assistant/imports/confirm") {
            val authContext = employeeJwt(call)
            val body = call.receive<AssistantImportConfirmRequest>()
            val result = context(authContext) { api.importsConfirm(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/assistant/messages/send") {
            val authContext = employeeJwt(call)
            val body = call.receive<AssistantSendRequest>()
            val result = context(authContext) { api.messagesSend(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/assistant/settings") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.settings(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/assistant/settings/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<AssistantSettingsRequest>()
            val result = context(authContext) { api.settingsUpdate(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/assistant/status") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.status(call) }
            call.respond(result)
        }
    }
}
