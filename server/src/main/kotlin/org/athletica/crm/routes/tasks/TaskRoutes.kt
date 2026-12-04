package org.athletica.crm.routes.tasks

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.TasksApi
import org.athletica.crm.api.generated.models.AssignTaskRequest
import org.athletica.crm.api.generated.models.AttachTaskUploadRequest
import org.athletica.crm.api.generated.models.BulkUpdateTasksResponse
import org.athletica.crm.api.generated.models.CreateTaskRequest
import org.athletica.crm.api.generated.models.DetachTaskUploadRequest
import org.athletica.crm.api.generated.models.TaskDetailRequest
import org.athletica.crm.api.generated.models.TaskDetailResponse
import org.athletica.crm.api.generated.models.TaskListRequest
import org.athletica.crm.api.generated.models.TaskListResponse
import org.athletica.crm.api.generated.models.UnassignTaskRequest
import org.athletica.crm.api.generated.models.UpdateTaskRequest
import org.athletica.crm.api.generated.models.UpdateTaskStatusRequest
import org.athletica.crm.api.generated.models.UploadResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.tasks.TaskStatus
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.tasks.Task
import org.athletica.crm.domain.tasks.TaskState
import org.athletica.crm.domain.tasks.Tasks
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.tasks.TaskDetailRow
import org.athletica.crm.read.tasks.TaskListQuery
import org.athletica.crm.read.uploads.UploadRow
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import kotlin.time.Duration.Companion.days

/** Реализация [TasksApi]: задачи — список, карточка, правка, статусы, исполнители и вложения. */
context(db: Database, minio: MinioService)
fun tasksApi(
    tasks: Tasks,
    employees: Employees,
    views: ReadViews,
): TasksApi =
    object : TasksApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: TaskListRequest): TaskListResponse = db.transaction { views.taskList.page(body.toQuery()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, body: TaskDetailRequest): TaskDetailResponse =
            db
                .transaction { views.taskDetail.byId(body.taskId) }
                .toResponse(minio)

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateTaskRequest): TaskDetailResponse =
            db
                .transaction {
                    val created =
                        tasks.new(
                            id = body.id,
                            title = body.title,
                            description = body.description,
                            clientId = body.clientId,
                            dueDate = body.dueDate,
                            dueDateEnd = body.dueDateEnd,
                        )
                    body.assigneeId?.let { assigneeId ->
                        created.assignTo(employees.byId(assigneeId)).save()
                    }
                    views.taskDetail.byId(created.id)
                }.toResponse(minio)

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateTaskRequest): TaskDetailResponse =
            db
                .transaction {
                    tasks
                        .byId(body.id)
                        .withNew(
                            newTitle = body.title,
                            newDescription = body.description,
                            newClientId = body.clientId,
                            newDueDate = body.dueDate,
                            newDueDateEnd = body.dueDateEnd,
                        ).save()
                    views.taskDetail.byId(body.id)
                }.toResponse(minio)

        context(ctx: EmployeeRequestContext)
        override suspend fun status(call: RoutingCall, body: UpdateTaskStatusRequest): BulkUpdateTasksResponse =
            db.transaction {
                tasks
                    .byIds(body.taskIds)
                    .map { it.withStatus(body.status) }
                    .forEach { it.save() }
                BulkUpdateTasksResponse(updated = body.taskIds.size)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun assign(call: RoutingCall, body: AssignTaskRequest): BulkUpdateTasksResponse =
            db.transaction {
                val employee = employees.byId(body.assigneeId)
                tasks
                    .byIds(body.taskIds)
                    .map { it.assignTo(employee) }
                    .forEach { it.save() }
                BulkUpdateTasksResponse(updated = body.taskIds.size)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun unassign(call: RoutingCall, body: UnassignTaskRequest): BulkUpdateTasksResponse =
            db.transaction {
                tasks
                    .byIds(body.taskIds)
                    .map { it.unassign() }
                    .forEach { it.save() }
                BulkUpdateTasksResponse(updated = body.taskIds.size)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun attach(call: RoutingCall, body: AttachTaskUploadRequest): TaskDetailResponse =
            db
                .transaction {
                    tasks.byId(body.taskId).attach(body.uploadId).save()
                    views.taskDetail.byId(body.taskId)
                }.toResponse(minio)

        context(ctx: EmployeeRequestContext)
        override suspend fun detach(call: RoutingCall, body: DetachTaskUploadRequest): TaskDetailResponse =
            db
                .transaction {
                    tasks.byId(body.taskId).detach(body.uploadId).save()
                    views.taskDetail.byId(body.taskId)
                }.toResponse(minio)
    }

/** Срок жизни подписанной ссылки на вложение. */
private val ATTACHMENT_URL_TTL = 7.days

/** Переводит задачу в статус [status] из запроса соответствующей командой агрегата. */
context(ctx: EmployeeRequestContext)
private fun Task.withStatus(status: TaskStatus): Task =
    when (status) {
        TaskStatus.COMPLETED -> complete()
        TaskStatus.PENDING -> moveTo(TaskState.Pending)
        TaskStatus.IN_PROGRESS -> moveTo(TaskState.InProgress)
        TaskStatus.PAUSED -> moveTo(TaskState.Paused)
    }

/** Преобразует запрос списка задач в параметры выборки. */
private fun TaskListRequest.toQuery() =
    TaskListQuery(
        onlyMine = onlyMine,
        statuses = statuses.toSet(),
        dueDateFrom = dueDateFrom,
        dueDateTo = dueDateTo,
        clientId = clientId,
        searchText = searchText?.takeIf { it.isNotBlank() },
        limit = limit,
        offset = offset,
    )

/** Дополняет карточку задачи подписанными ссылками на вложения. */
private suspend fun TaskDetailRow.toResponse(minio: MinioService) =
    TaskDetailResponse(
        id = id,
        createdBy = createdBy,
        createdByName = createdByName,
        assigneeId = assigneeId,
        assigneeName = assigneeName,
        clientId = clientId,
        clientName = clientName,
        title = title,
        description = description,
        status = status,
        dueDate = dueDate,
        dueDateEnd = dueDateEnd,
        completedAt = completedAt,
        createdAt = createdAt,
        attachments = attachments.map { it.toResponse(minio) },
    )

/** Подписывает ссылку на скачивание файла [UploadRow]. */
private suspend fun UploadRow.toResponse(minio: MinioService) =
    UploadResponse(
        id = id,
        url = minio.presignedGetUrl(objectKey, ttlSeconds = ATTACHMENT_URL_TTL.inWholeSeconds.toInt()),
        originalName = originalName,
        contentType = contentType,
        sizeBytes = sizeBytes,
    )
