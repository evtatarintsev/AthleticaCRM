package org.athletica.crm.read.clients

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.schemas.clients.ClientListItem
import org.athletica.crm.api.schemas.medicalcertificates.ExpiredMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateFilter
import org.athletica.crm.api.schemas.medicalcertificates.MissingMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.ValidMedicalCertificateState
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.employeeContext
import org.athletica.crm.medicalcertificates.MedicalCertificateFixture
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** Справка в списке клиентов: состояние в строке, фильтр с граничными датами и сортировка. */
class ClientListMedicalCertificateTest {
    private val view = DbClientListView()
    private val today = LocalDate(2026, 11, 29)
    private var org: OrgId? = null
    private val orgId get() = checkNotNull(org)

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Клиент [name] со справкой до [until] и файлом на проверке [pending]; без обоих — строки справки нет. */
    private suspend fun client(name: String, until: LocalDate? = null, pending: UploadId? = null): ClientId =
        orThrow {
            val id = ClientAppFixture.client(orgId, "+7 900 000-00-00", status = null, name = name)
            if (until != null || pending != null) {
                TestPostgres.db.sql("INSERT INTO client_medical_certificates (client_id, org_id, valid_until, pending_upload_id) VALUES (:id, :orgId, :until, :pending)")
                    .bind("id", id).bind("orgId", orgId).bind("until", until).bind("pending", pending).execute()
            }
            id
        }

    /** Имена клиентов страницы с фильтром [filter]. */
    private suspend fun names(filter: MedicalCertificateFilter? = null, sort: ClientSortCriterion? = null): List<String> = page(filter, sort).map { it.name }

    private suspend fun page(filter: MedicalCertificateFilter? = null, sort: ClientSortCriterion? = null): List<ClientListItem> =
        orThrow {
            TestPostgres.db.transaction {
                context(employeeContext(orgId = orgId)) {
                    view.page(ClientListQuery(today = today, medicalCertificate = filter, sort = listOfNotNull(sort, ClientSortCriterion(ClientSortColumn.NAME)))).clients
                }
            }
        }

    /** Справки до 28.11, 29.11, 12.12, 13.12, без справки и только на проверке. */
    private suspend fun givenBoundaries(enabled: Boolean = true) {
        org = orThrow { ClientAppFixture.org("Волна") }
        orThrow { MedicalCertificateFixture.setEnabled(orgId, enabled) }
        client("a-28.11", LocalDate(2026, 11, 28))
        client("b-29.11", LocalDate(2026, 11, 29))
        client("c-12.12", LocalDate(2026, 12, 12))
        client("d-13.12", LocalDate(2026, 12, 13))
        client("e-нет")
        client("f-проверка", pending = orThrow { MedicalCertificateFixture.upload(orgId, ClientAppFixture.account("+7 900 000-00-00")) })
    }

    @Test
    fun `фильтры совпадают с границами состояния в строке`() =
        runTest {
            givenBoundaries()

            assertEquals(listOf("b-29.11", "c-12.12"), names(MedicalCertificateFilter.EXPIRING))
            assertEquals(listOf("a-28.11"), names(MedicalCertificateFilter.EXPIRED))
            assertEquals(listOf("e-нет", "f-проверка"), names(MedicalCertificateFilter.MISSING))
            assertEquals(listOf("f-проверка"), names(MedicalCertificateFilter.PENDING))

            val rows = page().associateBy { it.name }
            assertEquals(ExpiredMedicalCertificateState(LocalDate(2026, 11, 28)), rows.getValue("a-28.11").medicalCertificate)
            assertEquals(ValidMedicalCertificateState(LocalDate(2026, 11, 29), true), rows.getValue("b-29.11").medicalCertificate)
            assertEquals(ValidMedicalCertificateState(LocalDate(2026, 12, 12), true), rows.getValue("c-12.12").medicalCertificate)
            assertEquals(ValidMedicalCertificateState(LocalDate(2026, 12, 13), false), rows.getValue("d-13.12").medicalCertificate)
            assertEquals(MissingMedicalCertificateState, rows.getValue("e-нет").medicalCertificate)
            assertEquals(true, rows.getValue("f-проверка").medicalCertificatePending)
        }

    @Test
    fun `сортировка по справке — без справки в конце в обоих направлениях`() =
        runTest {
            givenBoundaries()

            assertEquals(
                listOf("a-28.11", "b-29.11", "c-12.12", "d-13.12", "e-нет", "f-проверка"),
                names(sort = ClientSortCriterion(ClientSortColumn.MEDICAL_CERTIFICATE, ascending = true)),
            )
            assertEquals(
                listOf("d-13.12", "c-12.12", "b-29.11", "a-28.11", "e-нет", "f-проверка"),
                names(sort = ClientSortCriterion(ClientSortColumn.MEDICAL_CERTIFICATE, ascending = false)),
            )
        }

    @Test
    fun `при выключенной настройке справки нет, фильтр не действует`() =
        runTest {
            givenBoundaries(enabled = false)

            assertEquals(6, names(MedicalCertificateFilter.EXPIRED).size)
            page().forEach {
                assertNull(it.medicalCertificate)
                assertEquals(false, it.medicalCertificatePending)
            }
        }
}
