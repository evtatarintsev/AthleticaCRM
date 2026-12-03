package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface TasksApi {
    context(ctx: EmployeeRequestContext)
    suspend fun assign(call: RoutingCall, body: AssignTaskRequest): BulkUpdateTasksResponse
    context(ctx: EmployeeRequestContext)
    suspend fun attach(call: RoutingCall, body: AttachTaskUploadRequest): TaskDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateTaskRequest): TaskDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun detach(call: RoutingCall, body: DetachTaskUploadRequest): TaskDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, body: TaskDetailRequest): TaskDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: TaskListRequest): TaskListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun status(call: RoutingCall, body: UpdateTaskStatusRequest): BulkUpdateTasksResponse
    context(ctx: EmployeeRequestContext)
    suspend fun unassign(call: RoutingCall, body: UnassignTaskRequest): BulkUpdateTasksResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateTaskRequest): TaskDetailResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.tasksRoutes(api: TasksApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/tasks/assign") {
            val body = call.receive<AssignTaskRequest>()
            val result = context(employeeJwt(call)) { api.assign(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/attach") {
            val body = call.receive<AttachTaskUploadRequest>()
            val result = context(employeeJwt(call)) { api.attach(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/create") {
            val body = call.receive<CreateTaskRequest>()
            val result = context(employeeJwt(call)) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/detach") {
            val body = call.receive<DetachTaskUploadRequest>()
            val result = context(employeeJwt(call)) { api.detach(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/detail") {
            val body = call.receive<TaskDetailRequest>()
            val result = context(employeeJwt(call)) { api.detail(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/list") {
            val body = call.receive<TaskListRequest>()
            val result = context(employeeJwt(call)) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/status") {
            val body = call.receive<UpdateTaskStatusRequest>()
            val result = context(employeeJwt(call)) { api.status(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/unassign") {
            val body = call.receive<UnassignTaskRequest>()
            val result = context(employeeJwt(call)) { api.unassign(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/update") {
            val body = call.receive<UpdateTaskRequest>()
            val result = context(employeeJwt(call)) { api.update(call, body) }
            call.respond(result)
        }
    }
}
