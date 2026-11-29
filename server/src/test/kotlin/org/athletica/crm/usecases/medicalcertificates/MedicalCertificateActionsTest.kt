package org.athletica.crm.usecases.medicalcertificates

import arrow.core.Either
import arrow.core.raise.context.either
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestMinio
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.ClientProfileContext
import org.athletica.crm.core.ClientProfileContexts
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.domain.clients.DbClients
import org.athletica.crm.domain.medicalcertificates.DbMedicalCertificateSettings
import org.athletica.crm.domain.medicalcertificates.DbMedicalCertificates
import org.athletica.crm.domain.tasks.DbTasks
import org.athletica.crm.employeeContext
import org.athletica.crm.medicalcertificates.MedicalCertificateFixture
import org.athletica.crm.medicalcertificates.RecordingAuditLog
import org.athletica.crm.medicalcertificates.StoredCertificate
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asUuidOrNull
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Сценарии справок сотрудника и клиента кабинета ([MedicalCertificateActions]). */
class MedicalCertificateActionsTest {
    private val mom = "+7 903 123-45-67"
    private val audit = RecordingAuditLog()
    private val settings = DbMedicalCertificateSettings()
    private val actions =
        MedicalCertificateActions(TestPostgres.db, settings, DbMedicalCertificates(), DbClients(), DbTasks(), TestMinio.minioService, audit)
    private val jpeg = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte(), 0x01)

    private lateinit var cabinet: Triple<OrgId, ClientId, ClientAppAccountId>
    private val orgId get() = cabinet.first
    private val clientId get() = cabinet.second
    private val account get() = cabinet.third

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Организация с включённой (или выключенной при [enabled] = false) настройкой и клиентом кабинета. */
    private suspend fun given(enabled: Boolean = true) {
        cabinet = orThrow { MedicalCertificateFixture.cabinetClient(mom, enabled) }
    }

    /** Тренер без прав. */
    private fun trainer() = employeeContext(orgId = orgId)

    /** Контекст профиля мамы. */
    private suspend fun profile(): ClientProfileContext = orThrow { TestPostgres.db.transaction { context(ClientAppFixture.accountContext(account)) { ClientProfileContexts.profile(orgId, clientId) } } }

    private suspend fun stored() = orThrow { MedicalCertificateFixture.stored(clientId) }

    private suspend fun docs() = orThrow { MedicalCertificateFixture.docs(clientId) }

    private suspend fun tasks() = orThrow { MedicalCertificateFixture.taskStatuses(clientId) }

    private suspend fun file(name: String = "a.jpg"): UploadId = orThrow { MedicalCertificateFixture.upload(orgId, account, name) }

    private suspend fun upload() = orThrow { context(profile()) { actions.upload(jpeg, "photo.jpg", "image/jpeg") } }

    private fun code(result: Either<AppError, Unit>) = assertIs<Either.Left<AppError>>(result).value.code

    @Test
    fun `клиент показал справку — срок без документа`() =
        runTest {
            given()
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2027, 9, 1), null) } }

            assertEquals(StoredCertificate(LocalDate(2027, 9, 1), null, null), stored())
            assertEquals(emptyList(), docs())
            assertEquals(1, audit.events.size)
        }

    @Test
    fun `новая справка с документом заменяет прежний документ, без документа оставляет`() =
        runTest {
            given()
            val a = file("a.jpg")
            val b = file("b.jpg")
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2027, 3, 1), a) } }
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2027, 4, 1), null) } }
            assertEquals(listOf(a to "Медицинская справка"), docs())

            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2028, 3, 1), b) } }

            assertEquals(listOf(b to "Медицинская справка"), docs())
            assertEquals(LocalDate(2028, 3, 1), stored()?.validUntil)
        }

    @Test
    fun `снятие справки удаляет срок и документ`() =
        runTest {
            given()
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2027, 3, 1), file()) } }

            orThrow { context(trainer()) { actions.clear(clientId) } }

            assertEquals(StoredCertificate(null, null, null), stored())
            assertEquals(emptyList(), docs())
        }

    @Test
    fun `при выключенной настройке действия сотрудника и загрузка отклоняются`() =
        runTest {
            given(enabled = false)

            assertEquals("MEDICAL_CERTIFICATES_DISABLED", code(either { context(trainer()) { actions.set(clientId, LocalDate(2027, 3, 1), null) } }))
            assertEquals("MEDICAL_CERTIFICATES_DISABLED", code(either { context(profile()) { actions.upload(jpeg, "photo.jpg", "image/jpeg") } }))
            assertNull(stored())
            assertEquals(emptyList(), tasks())
            assertEquals(0, orThrow { TestPostgres.db.sql("SELECT count(*)::int AS n FROM uploads").firstOrNull { it.asInt("n") } })
        }

    @Test
    fun `первая загрузка — справка на проверке, задача, без документов и журнала`() =
        runTest {
            given()
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2026, 12, 10), null) } }
            audit.events.clear()

            upload()

            val certificate = assertNotNull(stored())
            assertEquals(LocalDate(2026, 12, 10), certificate.validUntil)
            val pending = assertNotNull(certificate.pendingUploadId)
            assertEquals(emptyList(), docs())
            assertEquals(listOf("PENDING"), tasks())
            assertEquals(emptyList(), audit.events)
            val author =
                orThrow {
                    TestPostgres.db.sql("SELECT uploaded_by IS NULL AS no_user, uploaded_by_client_account FROM uploads WHERE id = :id").bind("id", pending)
                        .firstOrNull { it.asBoolean("no_user") to it.asUuidOrNull("uploaded_by_client_account") }
                }
            assertEquals(true to account.value, author)
        }

    @Test
    fun `повторная загрузка заменяет файл и не создаёт задачу`() =
        runTest {
            given()
            upload()
            val first = stored()?.pendingUploadId

            upload()

            val second = assertNotNull(stored()?.pendingUploadId)
            assertTrue(first != second)
            assertEquals(listOf("PENDING"), tasks())
            assertEquals(emptyList(), docs())
        }

    @Test
    fun `параллельные загрузки создают одну задачу`() =
        runTest {
            given()

            coroutineScope { List(5) { async(Dispatchers.IO) { upload() } }.awaitAll() }

            assertEquals(listOf("PENDING"), tasks())
            assertNotNull(stored()?.pendingUploadId)
        }

    @Test
    fun `задачу закрыли вручную — новая загрузка создаёт новую задачу`() =
        runTest {
            given()
            upload()
            orThrow { TestPostgres.db.sql("UPDATE tasks SET status = 'COMPLETED', completed_at = now()").execute() }

            upload()

            assertEquals(listOf("COMPLETED", "PENDING"), tasks())
        }

    @Test
    fun `подтверждение тренером без права на задачи заменяет справку и завершает задачу`() =
        runTest {
            given()
            val a = file("a.jpg")
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2026, 12, 10), a) } }
            upload()
            val b = assertNotNull(stored()?.pendingUploadId)

            orThrow { context(trainer()) { actions.confirm(clientId, LocalDate(2027, 12, 10)) } }

            val certificate = assertNotNull(stored())
            assertEquals(LocalDate(2027, 12, 10), certificate.validUntil)
            assertNull(certificate.pendingUploadId)
            assertEquals(listOf(b to "Медицинская справка"), docs())
            assertEquals(listOf("COMPLETED"), tasks())
        }

    @Test
    fun `отклонение сбрасывает файл на проверке, текущая справка не меняется`() =
        runTest {
            given()
            val a = file("a.jpg")
            orThrow { context(trainer()) { actions.set(clientId, LocalDate(2026, 12, 10), a) } }
            upload()

            orThrow { context(trainer()) { actions.reject(clientId) } }

            val certificate = assertNotNull(stored())
            assertEquals(LocalDate(2026, 12, 10), certificate.validUntil)
            assertNull(certificate.pendingUploadId)
            assertEquals(listOf(a to "Медицинская справка"), docs())
            assertEquals(listOf("COMPLETED"), tasks())
        }

    @Test
    fun `без справки на проверке подтверждать и отклонять нечего`() =
        runTest {
            given()

            assertEquals("NO_PENDING_MEDICAL_CERTIFICATE", code(either { context(trainer()) { actions.confirm(clientId, LocalDate(2027, 1, 1)) } }))
            assertEquals("NO_PENDING_MEDICAL_CERTIFICATE", code(either { context(trainer()) { actions.reject(clientId) } }))
        }

    @Test
    fun `выключение при открытой задаче отклоняется, после её закрытия проходит`() =
        runTest {
            given()
            upload()

            assertEquals("MEDICAL_CERTIFICATES_HAS_OPEN_TASKS", code(either { context(trainer()) { actions.updateSettings(false) } }))
            assertTrue(orThrow { TestPostgres.db.transaction { context(trainer()) { settings.enabled() } } })

            orThrow { TestPostgres.db.sql("UPDATE tasks SET status = 'COMPLETED', completed_at = now()").execute() }
            orThrow { context(trainer()) { actions.updateSettings(false) } }
            orThrow { context(trainer()) { actions.updateSettings(true) } }

            assertNotNull(stored()?.pendingUploadId)
        }
}
