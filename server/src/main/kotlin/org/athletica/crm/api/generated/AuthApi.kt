package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface AuthApi {
    suspend fun branches(call: RoutingCall, body: AuthBranchesRequest): AuthBranchesResponse
    suspend fun confirmEmail(call: RoutingCall, body: ConfirmEmailRequest): ConfirmEmailResponse
    suspend fun forgotPassword(call: RoutingCall, body: ForgotPasswordRequest)
    suspend fun login(call: RoutingCall, body: LoginRequest): LoginResponse
    context(ctx: EmployeeRequestContext)
    suspend fun logout(call: RoutingCall)
    context(ctx: EmployeeRequestContext)
    suspend fun myBranches(call: RoutingCall): AuthBranchesResponse
    suspend fun refreshToken(call: RoutingCall): LoginResponse
    suspend fun resetPassword(call: RoutingCall, body: ResetPasswordRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun sessions(call: RoutingCall): SessionListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun sessionsTerminate(call: RoutingCall, body: TerminateSessionRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun sessionsTerminateOthers(call: RoutingCall)
    suspend fun signUp(call: RoutingCall, body: SignUpRequest): LoginResponse
    context(ctx: EmployeeRequestContext)
    suspend fun switchBranch(call: RoutingCall, body: SwitchBranchRequest): LoginResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.authRoutes(api: AuthApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    post("/api/auth/branches") {
        val body = call.receive<AuthBranchesRequest>()
        val result = api.branches(call, body)
        call.respond(result)
    }
    post("/api/auth/confirm-email") {
        val body = call.receive<ConfirmEmailRequest>()
        val result = api.confirmEmail(call, body)
        call.respond(result)
    }
    post("/api/auth/forgot-password") {
        val body = call.receive<ForgotPasswordRequest>()
        api.forgotPassword(call, body)
        call.respond(HttpStatusCode.OK, Unit)
    }
    post("/api/auth/login") {
        val body = call.receive<LoginRequest>()
        val result = api.login(call, body)
        call.respond(result)
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/logout") {
            context(employeeJwt(call)) { api.logout(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/auth/my-branches") {
            val result = context(employeeJwt(call)) { api.myBranches(call) }
            call.respond(result)
        }
    }
    post("/api/auth/refresh-token") {
        val result = api.refreshToken(call)
        call.respond(result)
    }
    post("/api/auth/reset-password") {
        val body = call.receive<ResetPasswordRequest>()
        api.resetPassword(call, body)
        call.respond(HttpStatusCode.OK, Unit)
    }
    authenticate("EmployeeJwt") {
        get("/api/auth/sessions") {
            val result = context(employeeJwt(call)) { api.sessions(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/sessions/terminate") {
            val body = call.receive<TerminateSessionRequest>()
            context(employeeJwt(call)) { api.sessionsTerminate(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/sessions/terminate-others") {
            context(employeeJwt(call)) { api.sessionsTerminateOthers(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    post("/api/auth/sign-up") {
        val body = call.receive<SignUpRequest>()
        val result = api.signUp(call, body)
        call.respond(result)
    }
    authenticate("EmployeeJwt") {
        post("/api/auth/switch-branch") {
            val body = call.receive<SwitchBranchRequest>()
            val result = context(employeeJwt(call)) { api.switchBranch(call, body) }
            call.respond(result)
        }
    }
}
