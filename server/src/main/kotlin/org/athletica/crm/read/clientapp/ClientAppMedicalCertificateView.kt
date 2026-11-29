package org.athletica.crm.read.clientapp

import arrow.core.raise.context.Raise
import arrow.core.raise.context.raise
import org.athletica.crm.core.ClientProfileContext
import org.athletica.crm.core.ClientProfileContexts
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.read.clients.FoundCertificate
import org.athletica.crm.read.clients.MedicalCertificateRow
import org.athletica.crm.read.clients.MedicalCertificateSql
import org.athletica.crm.read.clients.medicalCertificateRow
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant

/** Справка выбранного клиента в кабинете. */
interface ClientAppMedicalCertificateView {
    /**
     * Справка клиента профиля с состоянием на дату момента [now] в часовом поясе организации; `null` — настройка «Медицинские справки» выключена.
     * Нет подключённого доступа — `CLIENT_NOT_FOUND`.
     */
    context(ctx: ClientProfileContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun certificate(now: Instant): MedicalCertificateRow?
}

/** [ClientAppMedicalCertificateView] поверх PostgreSQL. */
class DbClientAppMedicalCertificateView : ClientAppMedicalCertificateView {
    context(ctx: ClientProfileContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun certificate(now: Instant): MedicalCertificateRow? {
        val found =
            tr.sql("${MedicalCertificateSql.SELECT}\nWHERE c.id = :clientId AND c.org_id = :orgId AND EXISTS (${ClientProfileContexts.CONNECTED_ACCESS_IDS})")
                .bind("accountId", ctx.accountId)
                .bind("orgId", ctx.orgId)
                .bind("clientId", ctx.clientId)
                .bind("now", now)
                .firstOrNull { FoundCertificate(it.medicalCertificateRow()) }
                ?: raise(ClientProfileContexts.clientNotFound(ctx.lang))
        return found.row
    }
}
