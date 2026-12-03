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
            val authContext = employeeJwt(call)
            val body = call.receive<AssignTaskRequest>()
            val result = context(authContext) { api.assign(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/attach") {
            val authContext = employeeJwt(call)
            val body = call.receive<AttachTaskUploadRequest>()
            val result = context(authContext) { api.attach(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateTaskRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/detach") {
            val authContext = employeeJwt(call)
            val body = call.receive<DetachTaskUploadRequest>()
            val result = context(authContext) { api.detach(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/detail") {
            val authContext = employeeJwt(call)
            val body = call.receive<TaskDetailRequest>()
            val result = context(authContext) { api.detail(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<TaskListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/status") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateTaskStatusRequest>()
            val result = context(authContext) { api.status(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/unassign") {
            val authContext = employeeJwt(call)
            val body = call.receive<UnassignTaskRequest>()
            val result = context(authContext) { api.unassign(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tasks/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateTaskRequest>()
            val result = context(authContext) { api.update(call, body) }
            call.respond(result)
        }
    }
}
