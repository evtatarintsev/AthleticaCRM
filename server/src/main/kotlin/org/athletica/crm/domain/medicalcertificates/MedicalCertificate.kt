package org.athletica.crm.domain.medicalcertificates

import arrow.core.raise.context.Raise
import arrow.core.raise.context.ensureNotNull
import kotlinx.datetime.LocalDate
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction

/**
 * Медицинская справка клиента: одна текущая, без истории. Документ справки — документ клиента
 * в «Документах» (ссылка по [docId]); справка на проверке — только загруженный файл [pendingUploadId].
 * Операции возвращают [MedicalCertificateChange] с документами, которые заменены и подлежат удалению.
 */
interface MedicalCertificate {
    /** Клиент справки. */
    val clientId: ClientId

    /** Последний день действия; `null` — справки нет. */
    val validUntil: LocalDate?

    /** Документ текущей справки в «Документах»; `null` — документа нет. */
    val docId: ClientDocId?

    /** Файл справки, загруженный клиентом и ждущий подтверждения. */
    val pendingUploadId: UploadId?

    /** Задача «Подтвердите медицинскую справку», созданная последней загрузкой. */
    val pendingTaskId: TaskId?

    /** Справка со сроком [date]; новый документ [newDocId] заменяет текущий, `null` — текущий остаётся. */
    fun withValidUntil(date: LocalDate, newDocId: ClientDocId?): MedicalCertificateChange

    /** Справка с файлом на проверке [uploadId] вместо прежнего; текущая справка не меняется. */
    fun withPending(uploadId: UploadId): MedicalCertificateChange

    /**
     * Подтверждённая справка: срок [date] и документ [newDocId], созданный из файла на проверке, заменяют
     * текущие. Без файла на проверке — `NO_PENDING_MEDICAL_CERTIFICATE`.
     */
    context(ctx: RequestContext, raise: Raise<AppError>)
    fun confirm(date: LocalDate, newDocId: ClientDocId): MedicalCertificateChange

    /** Справка без файла на проверке; без него — `NO_PENDING_MEDICAL_CERTIFICATE`. */
    context(ctx: RequestContext, raise: Raise<AppError>)
    fun reject(): MedicalCertificateChange

    /** Справка без срока и документа; файл на проверке остаётся. */
    fun cleared(): MedicalCertificateChange

    /** Сохраняет справку организации из [ctx]. */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun save()

    /**
     * Закрепляет за справкой новую задачу [taskId], если открытой задачи на подтверждение нет.
     * `true` — задачу нужно создать; справка должна быть уже сохранена.
     */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun reservePendingTask(taskId: TaskId): Boolean
}

/** Результат операции над справкой: новая [certificate] и документы [replacedDocs], которые нужно удалить. */
data class MedicalCertificateChange(
    /** Справка после операции. */
    val certificate: MedicalCertificate,
    /** Заменённые документы справки, которые удаляются из «Документов». */
    val replacedDocs: List<ClientDocId> = emptyList(),
)

/** Репозиторий справок клиентов. */
interface MedicalCertificates {
    /**
     * Справка клиента [clientId] организации из [ctx]; строки нет — справка без срока. Строка справки
     * блокируется до конца транзакции, чтобы параллельные изменения одного клиента шли по очереди.
     */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun byClient(clientId: ClientId): MedicalCertificate

    /** Число открытых задач на подтверждение справок организации из [ctx]. */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun openTaskCount(): Int
}

/** Справка из БД или новая, ещё не сохранённая. */
internal data class DbMedicalCertificate(
    override val clientId: ClientId,
    override val validUntil: LocalDate? = null,
    override val docId: ClientDocId? = null,
    override val pendingUploadId: UploadId? = null,
    override val pendingTaskId: TaskId? = null,
) : MedicalCertificate {
    override fun withValidUntil(date: LocalDate, newDocId: ClientDocId?): MedicalCertificateChange =
        if (newDocId == null) {
            MedicalCertificateChange(copy(validUntil = date))
        } else {
            MedicalCertificateChange(copy(validUntil = date, docId = newDocId), replaced(newDocId))
        }

    override fun withPending(uploadId: UploadId): MedicalCertificateChange = MedicalCertificateChange(copy(pendingUploadId = uploadId))

    context(ctx: RequestContext, raise: Raise<AppError>)
    override fun confirm(date: LocalDate, newDocId: ClientDocId): MedicalCertificateChange {
        requirePending()
        return MedicalCertificateChange(copy(validUntil = date, docId = newDocId, pendingUploadId = null), replaced(newDocId))
    }

    context(ctx: RequestContext, raise: Raise<AppError>)
    override fun reject(): MedicalCertificateChange {
        requirePending()
        return MedicalCertificateChange(copy(pendingUploadId = null))
    }

    override fun cleared(): MedicalCertificateChange = MedicalCertificateChange(copy(validUntil = null, docId = null), listOfNotNull(docId))

    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun save() {
        tr.sql(
            """
            INSERT INTO client_medical_certificates (client_id, org_id, valid_until, doc_id, pending_upload_id, updated_at)
            SELECT c.id, c.org_id, :validUntil, :docId, :pendingUploadId, now()
            FROM clients c WHERE c.id = :clientId AND c.org_id = :orgId
            ON CONFLICT (client_id) DO UPDATE
            SET valid_until = EXCLUDED.valid_until, doc_id = EXCLUDED.doc_id,
                pending_upload_id = EXCLUDED.pending_upload_id, updated_at = EXCLUDED.updated_at
            """.trimIndent(),
        )
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .bind("validUntil", validUntil)
            .bind("docId", docId)
            .bind("pendingUploadId", pendingUploadId)
            .execute()
    }

    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun reservePendingTask(taskId: TaskId): Boolean =
        tr.sql(
            """
            UPDATE client_medical_certificates m SET pending_task_id = :taskId
            WHERE m.client_id = :clientId AND m.org_id = :orgId
              AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.id = m.pending_task_id AND t.status <> 'COMPLETED')
            """.trimIndent(),
        )
            .bind("taskId", taskId)
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .execute() == 1L

    /** Текущий документ, если он заменяется документом [newDocId]. */
    private fun replaced(newDocId: ClientDocId): List<ClientDocId> = listOfNotNull(docId?.takeIf { it != newDocId })

    /** Поднимает `NO_PENDING_MEDICAL_CERTIFICATE`, если файла на проверке нет. */
    context(ctx: RequestContext, raise: Raise<AppError>)
    private fun requirePending() {
        ensureNotNull(pendingUploadId) {
            CommonDomainError("NO_PENDING_MEDICAL_CERTIFICATE", Messages.NoPendingMedicalCertificate.localize())
        }
    }
}
