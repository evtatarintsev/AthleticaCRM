package org.athletica.crm.domain.medicalcertificates

import arrow.core.raise.context.Raise
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean

/** Настройка «Медицинские справки» в таблице `medical_certificate_settings`. */
class DbMedicalCertificateSettings : MedicalCertificateSettings {
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun enabled(): Boolean =
        tr.sql("SELECT enabled FROM medical_certificate_settings WHERE org_id = :orgId")
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.asBoolean("enabled") }
            ?: false

    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun lockedEnabled(): Boolean =
        tr.sql("SELECT enabled FROM medical_certificate_settings WHERE org_id = :orgId FOR UPDATE")
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.asBoolean("enabled") }
            ?: false

    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun save(enabled: Boolean) {
        tr.sql(
            """
            INSERT INTO medical_certificate_settings (org_id, enabled, updated_at)
            VALUES (:orgId, :enabled, now())
            ON CONFLICT (org_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = EXCLUDED.updated_at
            """.trimIndent(),
        )
            .bind("orgId", ctx.orgId)
            .bind("enabled", enabled)
            .execute()
    }
}
