package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface ProfileApi {
    context(ctx: EmployeeRequestContext)
    suspend fun get(call: RoutingCall): AuthMeResponse
    context(ctx: EmployeeRequestContext)
    suspend fun changePassword(call: RoutingCall, body: ChangePasswordRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun resendEmailConfirmation(call: RoutingCall): ResendEmailConfirmationResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateMeRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.profileRoutes(api: ProfileApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/auth/me") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.get(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/me/change-password") {
            val authContext = employeeJwt(call)
            val body = call.receive<ChangePasswordRequest>()
            context(authContext) { api.changePassword(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/me/resend-email-confirmation") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.resendEmailConfirmation(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/me/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateMeRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
