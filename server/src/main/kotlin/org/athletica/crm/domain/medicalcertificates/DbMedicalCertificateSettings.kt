package org.athletica.crm.domain.medicalcertificates

import org.athletica.crm.core.RequestContext
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean

/** Настройка «Медицинские справки» в таблице `medical_certificate_settings`. */
class DbMedicalCertificateSettings : MedicalCertificateSettings {
    context(ctx: RequestContext, tr: Transaction)
    override suspend fun enabled(): Boolean =
        tr.sql("SELECT enabled FROM medical_certificate_settings WHERE org_id = :orgId")
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.asBoolean("enabled") }
            ?: false

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun lockedEnabled(): Boolean =
        tr.sql("SELECT enabled FROM medical_certificate_settings WHERE org_id = :orgId FOR UPDATE")
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.asBoolean("enabled") }
            ?: false

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun save(enabled: Boolean) {
        tr.sql(
            """
            INSERT INTO medical_certificate_settings (org_id, enabled, updated_at)
            VALUES (:orgId, :enabled, DEFAULT)
            ON CONFLICT (org_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = EXCLUDED.updated_at
            """.trimIndent(),
        )
            .bind("orgId", ctx.orgId)
            .bind("enabled", enabled)
            .execute()
    }
}
