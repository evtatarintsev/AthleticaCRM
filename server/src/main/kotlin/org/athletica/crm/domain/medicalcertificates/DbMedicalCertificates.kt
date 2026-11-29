package org.athletica.crm.domain.medicalcertificates

import arrow.core.raise.context.Raise
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.toClientDocId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.tasks.toTaskId
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asLocalDateOrNull
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asUuidOrNull

/** Справки клиентов в таблице `client_medical_certificates`. */
class DbMedicalCertificates : MedicalCertificates {
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun byClient(clientId: ClientId): MedicalCertificate {
        tr.sql(
            """
            INSERT INTO client_medical_certificates (client_id, org_id)
            SELECT c.id, c.org_id FROM clients c WHERE c.id = :clientId AND c.org_id = :orgId
            ON CONFLICT (client_id) DO NOTHING
            """.trimIndent(),
        )
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .execute()
        return tr.sql(
            """
            SELECT valid_until, doc_id, pending_upload_id, pending_task_id
            FROM client_medical_certificates
            WHERE client_id = :clientId AND org_id = :orgId
            FOR UPDATE
            """.trimIndent(),
        )
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .firstOrNull { row ->
                DbMedicalCertificate(
                    clientId = clientId,
                    validUntil = row.asLocalDateOrNull("valid_until"),
                    docId = row.asUuidOrNull("doc_id")?.toClientDocId(),
                    pendingUploadId = row.asUuidOrNull("pending_upload_id")?.toUploadId(),
                    pendingTaskId = row.asUuidOrNull("pending_task_id")?.toTaskId(),
                )
            }
            ?: DbMedicalCertificate(clientId)
    }

    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun openTaskCount(): Int =
        tr.sql(
            """
            SELECT COUNT(*) AS total
            FROM client_medical_certificates m JOIN tasks t ON t.id = m.pending_task_id
            WHERE m.org_id = :orgId AND t.status <> 'COMPLETED'
            """.trimIndent(),
        )
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.asLong("total").toInt() }
            ?: 0
}
