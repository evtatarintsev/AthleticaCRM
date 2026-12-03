package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.GroupId

interface GroupsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: GroupCreateRequest): GroupDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, id: GroupId): GroupDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun edit(call: RoutingCall, body: EditGroupRequest): GroupDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: GroupListRequest): GroupListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun listForSelect(call: RoutingCall): List<GroupSelectItem>
    context(ctx: EmployeeRequestContext)
    suspend fun roster(call: RoutingCall, groupId: GroupId): GroupRosterResponse
    context(ctx: EmployeeRequestContext)
    suspend fun sessions(call: RoutingCall, groupId: GroupId, from: LocalDate, to: LocalDate): GroupSessionsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun setDisciplines(call: RoutingCall, body: SetGroupDisciplinesRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun setEmployees(call: RoutingCall, body: SetGroupEmployeesRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun setSchedule(call: RoutingCall, body: SetGroupScheduleRequest): GroupDetailResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.groupsRoutes(api: GroupsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/groups/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<GroupCreateRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/detail") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { decodeJson<GroupId>(it) })
            val result = context(authContext) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/edit") {
            val authContext = employeeJwt(call)
            val body = call.receive<EditGroupRequest>()
            val result = context(authContext) { api.edit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<GroupListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/list-for-select") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.listForSelect(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/roster") {
            val authContext = employeeJwt(call)
            val groupId = param("groupId", call.request.queryParameters["groupId"], { decodeJson<GroupId>(it) })
            val result = context(authContext) { api.roster(call, groupId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/sessions") {
            val authContext = employeeJwt(call)
            val groupId = param("groupId", call.request.queryParameters["groupId"], { decodeJson<GroupId>(it) })
            val from = param("from", call.request.queryParameters["from"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val to = param("to", call.request.queryParameters["to"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(authContext) { api.sessions(call, groupId, from, to) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-disciplines") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetGroupDisciplinesRequest>()
            context(authContext) { api.setDisciplines(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-employees") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetGroupEmployeesRequest>()
            context(authContext) { api.setEmployees(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-schedule") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetGroupScheduleRequest>()
            val result = context(authContext) { api.setSchedule(call, body) }
            call.respond(result)
        }
    }
}
