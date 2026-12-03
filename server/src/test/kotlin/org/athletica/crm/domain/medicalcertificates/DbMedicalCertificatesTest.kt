package org.athletica.crm.domain.medicalcertificates

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.domain.clients.ClientDocName
import org.athletica.crm.domain.clients.DbClients
import org.athletica.crm.domain.clients.activeById
import org.athletica.crm.domain.clients.clientDoc
import org.athletica.crm.employeeContext
import org.athletica.crm.medicalcertificates.MedicalCertificateFixture
import org.athletica.crm.medicalcertificates.StoredCertificate
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlin.time.Clock

/** Тесты настройки и агрегата справки поверх PostgreSQL. */
class DbMedicalCertificatesTest {
    private val settings = DbMedicalCertificateSettings()
    private val certificates = DbMedicalCertificates()
    private val clients = DbClients()
    private val clientIdStub = ClientId.new()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    @Test
    fun `новая организация — выключено, сохранение и чтение`() =
        runTest {
            val ctx = employeeContext(orgId = newOrg())
            run {
                TestPostgres.db.transaction {
                    context(ctx) {
                        assertFalse(settings.enabled())
                        settings.save(true)
                        assertTrue(settings.enabled())
                        settings.save(false)
                        assertFalse(settings.enabled())
                    }
                }
            }
        }

    @Test
    fun `новый документ заменяет старый, без документа старый остаётся`() {
        val a = ClientDocId.new()
        val b = ClientDocId.new()
        val withA = DbMedicalCertificate(clientIdStub, LocalDate(2027, 3, 1), a)

        val sameDoc = withA.withValidUntil(LocalDate(2028, 3, 1), null)
        assertEquals(a, sameDoc.certificate.docId)
        assertEquals(emptyList(), sameDoc.replacedDocs)

        val newDoc = withA.withValidUntil(LocalDate(2028, 3, 1), b)
        assertEquals(b, newDoc.certificate.docId)
        assertEquals(listOf(a), newDoc.replacedDocs)
    }

    @Test
    fun `ручное удаление документа обнуляет ссылку и сохраняет срок`() =
        runTest {
            val orgId = newOrg()
            val ctx = employeeContext(orgId = orgId)
            val (clientId, docId) =
                run {
                    val clientId = ClientAppFixture.client(orgId, "+7 900 000-00-01", status = null)
                    val upload = MedicalCertificateFixture.upload(orgId, ClientAppFixture.account("+7 900 000-00-01"))
                    val doc = clientDoc(upload, ClientDocName.from("Медицинская справка", ctx.lang), Clock.System.now())
                    TestPostgres.db.transaction {
                        context(ctx) {
                            clients.activeById(clientId).attachDoc(doc).save()
                            certificates.byClient(clientId).withValidUntil(LocalDate(2027, 6, 1), doc.id).certificate.save()
                        }
                    }
                    clientId to doc.id
                }
            assertEquals(StoredCertificate(LocalDate(2027, 6, 1), docId, null), MedicalCertificateFixture.stored(clientId))

            TestPostgres.db.transaction { context(ctx) { clients.activeById(clientId).deleteDoc(docId).save() } }

            assertEquals(StoredCertificate(LocalDate(2027, 6, 1), null, null), MedicalCertificateFixture.stored(clientId))
        }

    /** Новая организация. */
    private suspend fun newOrg() = ClientAppFixture.org("Волна")
}
