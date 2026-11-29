package org.athletica.crm.usecases.medicalcertificates

import arrow.core.raise.context.Raise
import arrow.core.raise.context.ensure
import arrow.core.raise.context.ensureNotNull
import kotlinx.datetime.LocalDate
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.athletica.crm.core.ClientProfileContext
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.audit.logUpdate
import org.athletica.crm.domain.clients.ActiveClient
import org.athletica.crm.domain.clients.ClientDocName
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.clients.activeById
import org.athletica.crm.domain.clients.clientDoc
import org.athletica.crm.domain.medicalcertificates.MedicalCertificate
import org.athletica.crm.domain.medicalcertificates.MedicalCertificateChange
import org.athletica.crm.domain.medicalcertificates.MedicalCertificateSettings
import org.athletica.crm.domain.medicalcertificates.MedicalCertificates
import org.athletica.crm.domain.medicalcertificates.requireEnabled
import org.athletica.crm.domain.tasks.Tasks
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.storage.Transaction
import org.athletica.crm.usecases.upload.UploadAuthor
import org.athletica.crm.usecases.upload.storedUpload

/**
 * Действия с медицинскими справками: срок и документ от сотрудника, загрузка клиентом из кабинета,
 * подтверждение и отклонение справки на проверке, включение и выключение настройки.
 * Документы справки — документы агрегата `Client`, поэтому каждое действие меняет оба агрегата
 * в одной транзакции.
 */
class MedicalCertificateActions(
    private val db: Database,
    private val settings: MedicalCertificateSettings,
    private val certificates: MedicalCertificates,
    private val clients: Clients,
    private val tasks: Tasks,
    private val minio: MinioService,
    private val audit: AuditLog,
) {
    /**
     * Включает или выключает настройку организации. Выключение при открытых задачах на подтверждение
     * справок — `MEDICAL_CERTIFICATES_HAS_OPEN_TASKS` с их числом.
     */
    context(ctx: EmployeeRequestContext, raise: Raise<AppError>)
    suspend fun updateSettings(enabled: Boolean) {
        db.transaction {
            if (!enabled && settings.lockedEnabled()) {
                val open = certificates.openTaskCount()
                ensure(open == 0) {
                    CommonDomainError("MEDICAL_CERTIFICATES_HAS_OPEN_TASKS", Messages.MedicalCertificatesHasOpenTasks.localize(open))
                }
            }
            settings.save(enabled)
        }
    }

    /**
     * Задаёт срок [validUntil] справки клиента [clientId]. Файл [uploadId] становится документом
     * «Медицинская справка» и заменяет прежний документ справки; без файла прежний документ остаётся.
     */
    context(ctx: EmployeeRequestContext, raise: Raise<AppError>)
    suspend fun set(clientId: ClientId, validUntil: LocalDate, uploadId: UploadId?) {
        db.transaction {
            settings.requireEnabled()
            val doc = uploadId?.let { clientDoc(it, ClientDocName.from(Messages.MedicalCertificateDocName.localize())) }
            val client = clients.activeById(clientId).let { if (doc == null) it else it.attachDoc(doc) }
            certificates.byClient(clientId).withValidUntil(validUntil, doc?.id).applyTo(client)
        }
    }

    /** Снимает справку клиента [clientId]: срок и документ справки удаляются. */
    context(ctx: EmployeeRequestContext, raise: Raise<AppError>)
    suspend fun clear(clientId: ClientId) {
        db.transaction {
            settings.requireEnabled()
            certificates.byClient(clientId).cleared().applyTo(clients.activeById(clientId))
        }
    }

    /**
     * Подтверждает справку на проверке клиента [clientId] со сроком [validUntil]: её файл становится
     * документом «Медицинская справка», прежний документ справки удаляется, задача завершается системой.
     * Без справки на проверке — `NO_PENDING_MEDICAL_CERTIFICATE`.
     */
    context(ctx: EmployeeRequestContext, raise: Raise<AppError>)
    suspend fun confirm(clientId: ClientId, validUntil: LocalDate) {
        db.transaction {
            settings.requireEnabled()
            val certificate = certificates.byClient(clientId)
            val pending = ensureNotNull(certificate.pendingUploadId) { noPendingCertificate() }
            val doc = clientDoc(pending, ClientDocName.from(Messages.MedicalCertificateDocName.localize()))
            certificate.confirm(validUntil, doc.id).applyTo(clients.activeById(clientId).attachDoc(doc))
            certificate.completeTask()
        }
    }

    /**
     * Отклоняет справку на проверке клиента [clientId]: файл отбрасывается, текущая справка не меняется,
     * задача завершается системой. Без справки на проверке — `NO_PENDING_MEDICAL_CERTIFICATE`.
     */
    context(ctx: EmployeeRequestContext, raise: Raise<AppError>)
    suspend fun reject(clientId: ClientId) {
        db.transaction {
            settings.requireEnabled()
            val certificate = certificates.byClient(clientId)
            certificate.reject().applyTo(clients.activeById(clientId))
            certificate.completeTask()
        }
    }

    /**
     * Загрузка справки клиентом из кабинета: файл [bytes] становится справкой на проверке вместо прежней,
     * в «Документы» и журнал действий не попадает. Если открытой задачи на подтверждение нет, система
     * создаёт задачу «Подтвердите медицинскую справку». Выключенная настройка — `MEDICAL_CERTIFICATES_DISABLED`
     * до сохранения файла и ещё раз под блокировкой настройки перед записью, если её выключили во время
     * загрузки. Файл уже проверен на тип и размер маршрутом.
     */
    context(profile: ClientProfileContext, raise: Raise<AppError>)
    suspend fun upload(bytes: ByteArray, originalName: String, contentType: String) {
        db.transaction {
            context(SystemContexts.forOrg(profile.orgId)) {
                ensure(settings.enabled()) { uploadDisabled() }
            }
        }
        val stored = context(minio) { storedUpload(profile.orgId, bytes, originalName, contentType, profile.lang) }
        db.transaction {
            context(SystemContexts.forOrg(profile.orgId)) {
                ensure(settings.lockedEnabled()) { uploadDisabled() }
                stored.record(UploadAuthor.ClientAccount(profile.accountId))
                val certificate = certificates.byClient(profile.clientId).withPending(stored.id).certificate
                certificate.save()
                val taskId = TaskId.new()
                if (certificate.reservePendingTask(taskId)) {
                    tasks.new(
                        id = taskId,
                        title = NonBlankName.from(Messages.MedicalCertificateTaskTitle.localize()),
                        description = Messages.MedicalCertificateTaskDescription.localize(),
                        clientId = profile.clientId,
                        dueDate = null,
                        dueDateEnd = null,
                    )
                }
            }
        }
    }

    /**
     * Сохраняет изменение справки вместе с клиентом [client]: заменённые документы удаляются из
     * «Документов», клиент сохраняется раньше справки, чтобы её документ уже существовал. Пишет журнал действий.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
    private suspend fun MedicalCertificateChange.applyTo(client: ActiveClient) {
        replacedDocs.fold(client) { acc, docId -> acc.deleteDoc(docId) }.save()
        certificate.save()
        audit.logUpdate("medical_certificate", certificate.clientId, Json.encodeToString(certificate.auditData()))
    }

    /** Завершает от имени системы задачу на подтверждение справки, если она есть. */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    private suspend fun MedicalCertificate.completeTask() {
        val taskId = pendingTaskId ?: return
        context(SystemContexts.forOrg(ctx.orgId)) { tasks.completeBySystem(taskId) }
    }

    /** Ошибка `MEDICAL_CERTIFICATES_DISABLED` на языке клиента [profile]. */
    context(profile: ClientProfileContext)
    private fun uploadDisabled() = CommonDomainError("MEDICAL_CERTIFICATES_DISABLED", Messages.MedicalCertificatesDisabled.localize(profile.lang))

    /** Ошибка `NO_PENDING_MEDICAL_CERTIFICATE`. */
    context(ctx: RequestContext)
    private fun noPendingCertificate() = CommonDomainError("NO_PENDING_MEDICAL_CERTIFICATE", Messages.NoPendingMedicalCertificate.localize())
}

/** Данные справки для журнала действий. */
@Serializable
private data class MedicalCertificateAuditData(
    /** Последний день действия. */
    val validUntil: LocalDate?,
    /** Документ справки. */
    val docId: ClientDocId?,
    /** Файл на проверке. */
    val pendingUploadId: UploadId?,
)

/** Снимок справки для журнала действий. */
private fun MedicalCertificate.auditData() = MedicalCertificateAuditData(validUntil, docId, pendingUploadId)
