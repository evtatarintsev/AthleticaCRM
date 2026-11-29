package org.athletica.crm.read.clientapp

import arrow.core.Either
import arrow.core.raise.context.either
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.schemas.medicalcertificates.ValidMedicalCertificateState
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.ClientProfileContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientAppSessionId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.core.money.Currency
import org.athletica.crm.medicalcertificates.MedicalCertificateFixture
import org.athletica.crm.read.clients.MedicalCertificateRow
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.time.Instant

/** Справка в кабинете: состояние по подключённому доступу, чужой клиент и выключенная настройка. */
class ClientAppMedicalCertificateViewTest {
    private val view = DbClientAppMedicalCertificateView()
    private val now = Instant.parse("2026-11-29T09:00:00Z")

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    private suspend fun read(profile: ClientProfileContext): Either<AppError, MedicalCertificateRow?> = either { TestPostgres.db.transaction { context(profile) { view.certificate(now) } } }

    @Test
    fun `справка своего клиента, чужой клиент — CLIENT_NOT_FOUND`() =
        runTest {
            val (orgId, clientId, account) = orThrow { MedicalCertificateFixture.cabinetClient("+7 903 123-45-67") }
            val stranger = orThrow { ClientAppFixture.client(orgId, "+7 999 000-00-00", status = null) }
            orThrow {
                TestPostgres.db.sql("INSERT INTO client_medical_certificates (client_id, org_id, valid_until) VALUES (:id, :orgId, '2026-12-10')")
                    .bind("id", clientId).bind("orgId", orgId).execute()
            }
            val own = ClientProfileContext(account, ClientAppSessionId.new(), orgId, clientId, Currency.RUB, Lang.RU)

            val row = assertNotNull(assertIs<Either.Right<MedicalCertificateRow?>>(read(own)).value)
            assertEquals(ValidMedicalCertificateState(LocalDate(2026, 12, 10), true), row.state)
            assertNull(row.document)

            val foreign = own.copy(clientId = stranger)
            assertEquals("CLIENT_NOT_FOUND", assertIs<Either.Left<AppError>>(read(foreign)).value.code)
        }

    @Test
    fun `при выключенной настройке справки нет`() =
        runTest {
            val (orgId, clientId, account) = orThrow { MedicalCertificateFixture.cabinetClient("+7 903 123-45-67", enabled = false) }
            val own = ClientProfileContext(account, ClientAppSessionId.new(), orgId, clientId, Currency.RUB, Lang.RU)

            assertNull(assertIs<Either.Right<MedicalCertificateRow?>>(read(own)).value)
        }
}
