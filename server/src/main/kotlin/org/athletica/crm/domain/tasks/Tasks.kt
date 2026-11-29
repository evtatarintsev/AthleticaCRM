package org.athletica.crm.domain.tasks

import arrow.core.raise.context.Raise
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant

/** Репозиторий задач. */
interface Tasks {
    /** Возвращает задачу по идентификатору. Бросает ошибку если задача не найдена или принадлежит другой организации. */
    context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun byId(id: TaskId): Task

    /**
     * Возвращает список задач по идентификаторам.
     * Если хотя бы один идентификатор не найден или принадлежит другой организации — бросает ошибку.
     * Порядок результата соответствует порядку [ids].
     */
    context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun byIds(ids: List<TaskId>): List<Task>

    /**
     * Создаёт новую задачу со статусом PENDING и сохраняет её в БД.
     * Автор — сотрудник из [ctx]; в системном контексте задача создаётся без автора («Система»).
     * Исполнитель и вложения устанавливаются отдельными операциями на агрегате.
     */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun new(
        id: TaskId,
        title: NonBlankName,
        description: String,
        clientId: ClientId?,
        dueDate: Instant?,
        dueDateEnd: Instant?,
    ): Task

    /**
     * Завершает задачу [id] от имени системы, без проверки прав сотрудника: так система закрывает
     * задачи, которые сама создала. Уже завершённая или удалённая задача не меняется.
     */
    context(ctx: SystemRequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun completeBySystem(id: TaskId)
}
