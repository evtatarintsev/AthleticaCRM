package org.athletica.crm.domain.tasks

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.actingEmployeeId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.toClientId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.core.tasks.TaskStatus
import org.athletica.crm.core.tasks.toTaskId
import org.athletica.crm.domain.clients.clientInOrg
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asInstantOrNull
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import org.athletica.crm.storage.asUuidOrNull
import kotlin.time.Clock
import kotlin.time.Instant

/** Реализация репозитория задач на основе PostgreSQL через R2DBC. */
class DbTasks(
    /** Источник времени для создания, завершения и обновления задач. */
    private val clock: Clock,
) : Tasks {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun byId(id: TaskId): Task = byIds(listOf(id)).first()

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun byIds(ids: List<TaskId>): List<Task> {
        if (ids.isEmpty()) {
            return emptyList()
        }

        val rows =
            tr.sql(
                """
                SELECT id, org_id, created_by, assignee_id, client_id, title, description,
                       status, due_date, due_date_end, completed_at, created_at
                FROM tasks
                WHERE id = ANY(:ids) AND org_id = :orgId
                """.trimIndent(),
            )
                .bind("ids", ids)
                .bind("orgId", ctx.orgId)
                .list { row -> row.toDbTask(emptyList()) }

        val foundIds = rows.map { it.id }.toSet()
        val missing = ids.filter { it !in foundIds }
        if (missing.isNotEmpty()) {
            throw CommonDomainError("TASK_NOT_FOUND", "Задача не найдена")
        }

        val attachmentsByTask = loadAttachments(rows.map { it.id }, tr)
        val byId =
            rows.associate {
                val attachments = attachmentsByTask[it.id] ?: emptyList()
                it.id to it.copy(attachments = attachments, persistedAttachments = attachments)
            }
        return ids.map { byId.getValue(it) }
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun new(
        id: TaskId,
        title: NonBlankName,
        description: String,
        clientId: ClientId?,
        dueDate: Instant?,
        dueDateEnd: Instant?,
    ): Task {
        clientId?.let { ensure(clientInOrg(ctx.orgId, it)) { CommonDomainError("CLIENT_NOT_FOUND", Messages.ClientNotFound.localize()) } }
        val now = clock.now()
        tr.sql(
            """
            INSERT INTO tasks (id, org_id, created_by, assignee_id, client_id, title, description,
                               status, due_date, due_date_end, created_at, updated_at)
            VALUES (:id, :orgId, :createdBy, NULL, :clientId, :title, :description,
                   'PENDING', :dueDate, :dueDateEnd, :now, :now)
            """.trimIndent(),
        )
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .bind("createdBy", ctx.actingEmployeeId)
            .bind("clientId", clientId)
            .bind("title", title.value)
            .bind("description", description)
            .bind("dueDate", dueDate)
            .bind("dueDateEnd", dueDateEnd)
            .bind("now", now)
            .onViolation("tasks_pkey") { CommonDomainError("TASK_ALREADY_EXISTS", "Задача с таким идентификатором уже существует") }
            .execute()

        return DbTask(
            id = id,
            orgId = ctx.orgId,
            createdBy = ctx.actingEmployeeId,
            assigneeId = null,
            clientId = clientId,
            title = title.value,
            description = description,
            state = TaskState.Pending,
            dueDate = dueDate,
            dueDateEnd = dueDateEnd,
            createdAt = now,
            attachments = emptyList(),
            persistedAttachments = emptyList(),
            clock = clock,
        )
    }

    context(ctx: SystemRequestContext, tr: Transaction)
    override suspend fun completeBySystem(id: TaskId) {
        val now = clock.now()
        tr.sql(
            """
            UPDATE tasks SET status = 'COMPLETED', completed_at = :now, updated_at = :now
            WHERE id = :id AND org_id = :orgId AND status <> 'COMPLETED'
            """.trimIndent(),
        )
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .bind("now", now)
            .execute()
    }

    /** Загружает вложения для списка задач одним запросом. */
    private suspend fun loadAttachments(
        taskIds: List<TaskId>,
        tr: Transaction,
    ): Map<TaskId, List<org.athletica.crm.core.entityids.UploadId>> {
        if (taskIds.isEmpty()) {
            return emptyMap()
        }
        return tr.sql(
            "SELECT task_id, upload_id FROM task_attachments WHERE task_id = ANY(:taskIds)",
        )
            .bind("taskIds", taskIds)
            .list { row ->
                val taskId = row.asUuid("task_id").toTaskId()
                val uploadId = row.asUuid("upload_id").toUploadId()
                taskId to uploadId
            }
            .groupBy({ it.first }, { it.second })
    }

    private fun io.r2dbc.spi.Row.toDbTask(attachments: List<org.athletica.crm.core.entityids.UploadId>): DbTask =
        DbTask(
            id = asUuid("id").toTaskId(),
            orgId = org.athletica.crm.core.entityids.OrgId(asUuid("org_id")),
            createdBy = asUuidOrNull("created_by")?.toEmployeeId(),
            assigneeId = asUuidOrNull("assignee_id")?.toEmployeeId(),
            clientId = asUuidOrNull("client_id")?.toClientId(),
            title = asString("title"),
            description = asString("description"),
            state = taskState(),
            dueDate = asInstantOrNull("due_date"),
            dueDateEnd = asInstantOrNull("due_date_end"),
            createdAt = asInstant("created_at"),
            attachments = attachments,
            persistedAttachments = attachments,
            clock = clock,
        )

    /** Состояние задачи из колонок `status` и `completed_at`. */
    private fun io.r2dbc.spi.Row.taskState(): TaskState =
        when (TaskStatus.valueOf(asString("status"))) {
            TaskStatus.PENDING -> TaskState.Pending
            TaskStatus.IN_PROGRESS -> TaskState.InProgress
            TaskStatus.PAUSED -> TaskState.Paused
            TaskStatus.COMPLETED -> TaskState.Completed(asInstant("completed_at"))
        }
}
