package org.athletica.crm.core.medicalcertificates

import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.MedicalCertificateStateSchemaExpired
import org.athletica.crm.api.generated.models.MedicalCertificateStateSchemaMissing
import org.athletica.crm.api.generated.models.MedicalCertificateStateSchemaValid
import kotlin.test.Test
import kotlin.test.assertEquals

/** Сценарии состояния справки из спецификации `medical-certificates`. */
class MedicalCertificateRuleTest {
    private val today = LocalDate(2026, 11, 29)

    @Test
    fun `без срока справки нет`() {
        assertEquals(MedicalCertificateStateSchemaMissing, MedicalCertificateRule.state(null, today))
    }

    @Test
    fun `последний день — действительна и скоро закончится`() {
        assertEquals(MedicalCertificateStateSchemaValid(today, true), MedicalCertificateRule.state(today, today))
    }

    @Test
    fun `вчера — просрочена`() {
        val yesterday = LocalDate(2026, 11, 28)
        assertEquals(MedicalCertificateStateSchemaExpired(yesterday), MedicalCertificateRule.state(yesterday, today))
    }

    @Test
    fun `граница скоро — 14 дней без признака, 13 с признаком`() {
        assertEquals(MedicalCertificateStateSchemaValid(LocalDate(2026, 12, 13), false), MedicalCertificateRule.state(LocalDate(2026, 12, 13), today))
        assertEquals(MedicalCertificateStateSchemaValid(LocalDate(2026, 12, 12), true), MedicalCertificateRule.state(LocalDate(2026, 12, 12), today))
    }
}
