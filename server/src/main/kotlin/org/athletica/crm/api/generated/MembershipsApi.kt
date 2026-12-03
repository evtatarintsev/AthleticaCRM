package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface MembershipsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun close(call: RoutingCall, body: CloseMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun extend(call: RoutingCall, body: ExtendMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun freeze(call: RoutingCall, body: FreezeMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun history(call: RoutingCall, body: MembershipHistoryRequest): MembershipHistoryResponse
    context(ctx: EmployeeRequestContext)
    suspend fun issue(call: RoutingCall, body: IssueMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: MembershipListRequest): MembershipListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun repayDebt(call: RoutingCall, body: RepayDebtRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun revoke(call: RoutingCall, body: RevokeMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun unfreeze(call: RoutingCall, body: UnfreezeMembershipRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun unpaidSessions(call: RoutingCall, body: UnpaidSessionsRequest): UnpaidSessionsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.membershipsRoutes(api: MembershipsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/memberships/close") {
            val authContext = employeeJwt(call)
            val body = call.receive<CloseMembershipRequest>()
            context(authContext) { api.close(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/extend") {
            val authContext = employeeJwt(call)
            val body = call.receive<ExtendMembershipRequest>()
            context(authContext) { api.extend(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/freeze") {
            val authContext = employeeJwt(call)
            val body = call.receive<FreezeMembershipRequest>()
            context(authContext) { api.freeze(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/history") {
            val authContext = employeeJwt(call)
            val body = call.receive<MembershipHistoryRequest>()
            val result = context(authContext) { api.history(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/issue") {
            val authContext = employeeJwt(call)
            val body = call.receive<IssueMembershipRequest>()
            context(authContext) { api.issue(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<MembershipListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/repay-debt") {
            val authContext = employeeJwt(call)
            val body = call.receive<RepayDebtRequest>()
            context(authContext) { api.repayDebt(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/revoke") {
            val authContext = employeeJwt(call)
            val body = call.receive<RevokeMembershipRequest>()
            context(authContext) { api.revoke(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/unfreeze") {
            val authContext = employeeJwt(call)
            val body = call.receive<UnfreezeMembershipRequest>()
            context(authContext) { api.unfreeze(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/memberships/unpaid-sessions") {
            val authContext = employeeJwt(call)
            val body = call.receive<UnpaidSessionsRequest>()
            val result = context(authContext) { api.unpaidSessions(call, body) }
            call.respond(result)
        }
    }
}
