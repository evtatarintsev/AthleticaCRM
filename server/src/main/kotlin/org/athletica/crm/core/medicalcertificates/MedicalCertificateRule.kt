package org.athletica.crm.core.medicalcertificates

import kotlinx.datetime.LocalDate
import kotlinx.datetime.daysUntil
import org.athletica.crm.api.schemas.medicalcertificates.ExpiredMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateFilter
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateStateSchema
import org.athletica.crm.api.schemas.medicalcertificates.MissingMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.ValidMedicalCertificateState

/**
 * Единственное правило состояния медицинской справки: и состояние в ответах, и SQL-фильтры списка
 * строятся отсюда, чтобы границы «скоро закончится» и «просрочена» не расходились.
 */
object MedicalCertificateRule {
    /** Справка «скоро закончится», если до последнего дня осталось меньше стольких дней. */
    const val EXPIRING_SOON_DAYS = 14

    /** Состояние справки со сроком [validUntil] на дату [today]; `null` срока — справки нет. */
    fun state(validUntil: LocalDate?, today: LocalDate): MedicalCertificateStateSchema =
        when {
            validUntil == null -> MissingMedicalCertificateState
            validUntil < today -> ExpiredMedicalCertificateState(validUntil)
            else -> ValidMedicalCertificateState(validUntil, today.daysUntil(validUntil) < EXPIRING_SOON_DAYS)
        }

    /**
     * SQL-условие фильтра [filter] по строке `client_medical_certificates` под псевдонимом `mc`
     * (присоединённой через `LEFT JOIN`) на дату параметра `:today`.
     */
    fun sql(filter: MedicalCertificateFilter): String =
        when (filter) {
            MedicalCertificateFilter.MISSING -> "mc.valid_until IS NULL"
            MedicalCertificateFilter.EXPIRING -> "(mc.valid_until >= :today::date AND mc.valid_until < :today::date + $EXPIRING_SOON_DAYS)"
            MedicalCertificateFilter.EXPIRED -> "mc.valid_until < :today::date"
            MedicalCertificateFilter.PENDING -> "mc.pending_upload_id IS NOT NULL"
        }
}
