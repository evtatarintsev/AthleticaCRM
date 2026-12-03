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
            val body = call.receive<GroupCreateRequest>()
            val result = context(employeeJwt(call)) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/detail") {
            val id = param("id", call.request.queryParameters["id"], { decodeJson<GroupId>(it) })
            val result = context(employeeJwt(call)) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/edit") {
            val body = call.receive<EditGroupRequest>()
            val result = context(employeeJwt(call)) { api.edit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/list") {
            val body = call.receive<GroupListRequest>()
            val result = context(employeeJwt(call)) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/list-for-select") {
            val result = context(employeeJwt(call)) { api.listForSelect(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/roster") {
            val groupId = param("groupId", call.request.queryParameters["groupId"], { decodeJson<GroupId>(it) })
            val result = context(employeeJwt(call)) { api.roster(call, groupId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/groups/sessions") {
            val groupId = param("groupId", call.request.queryParameters["groupId"], { decodeJson<GroupId>(it) })
            val from = param("from", call.request.queryParameters["from"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val to = param("to", call.request.queryParameters["to"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(employeeJwt(call)) { api.sessions(call, groupId, from, to) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-disciplines") {
            val body = call.receive<SetGroupDisciplinesRequest>()
            context(employeeJwt(call)) { api.setDisciplines(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-employees") {
            val body = call.receive<SetGroupEmployeesRequest>()
            context(employeeJwt(call)) { api.setEmployees(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/groups/set-schedule") {
            val body = call.receive<SetGroupScheduleRequest>()
            val result = context(employeeJwt(call)) { api.setSchedule(call, body) }
            call.respond(result)
        }
    }
}
