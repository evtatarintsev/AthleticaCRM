package org.athletica.crm.domain.medicalcertificates

import arrow.core.raise.context.Raise
import arrow.core.raise.context.ensure
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction

/** Настройка организации «Медицинские справки»: включён ли контроль справок клиентов. */
interface MedicalCertificateSettings {
    /** Включена ли настройка у организации из [ctx]; пока её не сохраняли — выключена. */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun enabled(): Boolean

    /**
     * Включена ли настройка, как [enabled], но строка настройки блокируется до конца транзакции:
     * выключение и создание задачи на подтверждение не проходят одновременно.
     */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun lockedEnabled(): Boolean

    /** Сохраняет настройку организации из [ctx]: включена, если [enabled]. */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun save(enabled: Boolean)
}

/** Поднимает `MEDICAL_CERTIFICATES_DISABLED`, если настройка организации из [ctx] выключена. */
context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
suspend fun MedicalCertificateSettings.requireEnabled() {
    ensure(enabled()) { medicalCertificatesDisabled() }
}

/** Ошибка `MEDICAL_CERTIFICATES_DISABLED` на языке [ctx]. */
context(ctx: RequestContext)
fun medicalCertificatesDisabled() = CommonDomainError("MEDICAL_CERTIFICATES_DISABLED", Messages.MedicalCertificatesDisabled.localize())
