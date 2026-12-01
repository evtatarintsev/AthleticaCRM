package org.athletica.crm.core.medicalcertificates

import kotlinx.datetime.LocalDate
import org.athletica.crm.api.schemas.medicalcertificates.ExpiredMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.MissingMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.ValidMedicalCertificateState
import kotlin.test.Test
import kotlin.test.assertEquals

/** Сценарии состояния справки из спецификации `medical-certificates`. */
class MedicalCertificateRuleTest {
    private val today = LocalDate(2026, 11, 29)

    @Test
    fun `без срока справки нет`() {
        assertEquals(MissingMedicalCertificateState, MedicalCertificateRule.state(null, today))
    }

    @Test
    fun `последний день — действительна и скоро закончится`() {
        assertEquals(ValidMedicalCertificateState(today, true), MedicalCertificateRule.state(today, today))
    }

    @Test
    fun `вчера — просрочена`() {
        val yesterday = LocalDate(2026, 11, 28)
        assertEquals(ExpiredMedicalCertificateState(yesterday), MedicalCertificateRule.state(yesterday, today))
    }

    @Test
    fun `граница скоро — 14 дней без признака, 13 с признаком`() {
        assertEquals(ValidMedicalCertificateState(LocalDate(2026, 12, 13), false), MedicalCertificateRule.state(LocalDate(2026, 12, 13), today))
        assertEquals(ValidMedicalCertificateState(LocalDate(2026, 12, 12), true), MedicalCertificateRule.state(LocalDate(2026, 12, 12), today))
    }
}
