package org.athletica.crm.domain.clients

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Gender
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.entityids.toBranchId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asString
import org.athletica.crm.testDocName
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.time.Clock
import kotlin.uuid.Uuid

/**
 * Регрессионные тесты прикрепления и удаления документов клиента через [AuditClients]
 * поверх реальных [DbClients] и [PostgresAuditLog] — так, как клиенты собраны в `Di.kt`.
 */
class AuditDbClientsDocsTest {
    private val orgId = OrgId.new()
    private val userId = UserId.new()
    private val branchId = Uuid.generateV7()

    private val ctx =
        employeeContext(
            lang = Lang.EN,
            orgId = orgId,
            currency = Currency.RUB,
            userId = userId,
            branchId = branchId.toBranchId(),
            employeeId = EmployeeId.new(),
            username = "test@example.com",
            clientIp = "127.0.0.1",
            permissions = EmployeePermission(),
        )

    private val clients = AuditClients(DbClients(), PostgresAuditLog())

    /** Очищает базу и создаёт организацию, пользователя и филиал. */
    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId).bind("name", "Org").execute()
            TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId).bind("login", "test@example.com").bind("hash", "hash").execute()
            TestPostgres.db.sql("INSERT INTO branches (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", branchId).bind("orgId", orgId).bind("name", "Основной").execute()
        }
    }

    /** Создаёт запись о загруженном файле и возвращает её идентификатор. */
    private suspend fun insertUpload(org: OrgId = orgId): UploadId =
        run {
            val id = Uuid.generateV7()
            TestPostgres.db.sql(
                """
                INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
                VALUES (:id, :orgId, :userId, :key, 'scan.jpg', 'image/jpeg', 1024)
                """.trimIndent(),
            )
                .bind("id", id)
                .bind("orgId", org)
                .bind("userId", userId)
                .bind("key", "uploads/$id")
                .execute()
            return id.toUploadId()
        }

    /** Создаёт клиента так же, как форма веб-клиента: только имя, пол по умолчанию. */
    private suspend fun newClient(): ClientId {
        val id = ClientId.new()
        run {
            TestPostgres.db.transaction {
                context(ctx) { clients.new(id, testName("Клиент"), null, null, Gender.MALE).save() }
            }
        }
        return id
    }

    /** Количество документов клиента [clientId] в базе. */
    private suspend fun countDocs(clientId: ClientId): Long =
        run {
            TestPostgres.db.sql("SELECT COUNT(*) FROM client_docs WHERE client_id = :id")
                .bind("id", clientId)
                .firstOrNull { it.asLong(0) } ?: 0L
        }

    @Test
    fun `attachDoc и save сохраняют документ и пишут событие аудита`() =
        run {
            runTest {
                val clientId = newClient()
                val uploadId = insertUpload()
                val doc = clientDoc(uploadId, testDocName("scan.jpg"), Clock.System.now())

                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            (clients.byId(clientId) as ActiveClient).attachDoc(doc).save()
                        }
                    }
                }

                assertEquals(1L, countDocs(clientId))
                val auditTypes =
                    TestPostgres.db.sql("SELECT action_type FROM audit_logs WHERE entity_type = 'client_doc' AND entity_id = :id")
                        .bind("id", doc.id)
                        .list { it.asString("action_type") }
                assertEquals(listOf("create"), auditTypes)
            }
        }

    @Test
    fun `файл и источник другой организации отклоняются при создании, правке и прикреплении документа`() =
        runTest {
            val clientId = newClient()
            val foreignOrg = OrgId.new()
            val foreignSource = LeadSourceId.new()
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, 'Чужая')").bind("id", foreignOrg).execute()
            TestPostgres.db.sql("INSERT INTO lead_sources (id, org_id, name) VALUES (:id, :orgId, 'Чужой')")
                .bind("id", foreignSource).bind("orgId", foreignOrg).execute()
            val foreignFile = insertUpload(foreignOrg)

            suspend fun code(block: suspend context(EmployeeRequestContext, Transaction) () -> Unit) = assertFailsWith<CommonDomainError> { TestPostgres.db.transaction { context(ctx, this) { block() } } }.code

            assertEquals("UPLOAD_NOT_FOUND", code { clients.new(ClientId.new(), testName("Новый"), foreignFile, null, Gender.MALE) })
            assertEquals("LEAD_SOURCE_NOT_FOUND", code { clients.new(ClientId.new(), testName("Новый"), null, null, Gender.MALE, foreignSource) })
            assertEquals("UPLOAD_NOT_FOUND", code { clients.activeById(clientId).withNew(testName("Клиент"), foreignFile, null, Gender.MALE).save() })
            assertEquals(
                "LEAD_SOURCE_NOT_FOUND",
                code { clients.activeById(clientId).withNew(testName("Клиент"), null, null, Gender.MALE, foreignSource).save() },
            )
            val doc = clientDoc(foreignFile, testDocName("scan.jpg"), Clock.System.now())
            assertEquals("UPLOAD_NOT_FOUND", code { clients.activeById(clientId).attachDoc(doc).save() })

            assertEquals(0L, countDocs(clientId))
            val clientRows =
                TestPostgres.db.sql("SELECT COUNT(*) FROM clients WHERE avatar_id IS NULL AND lead_source_id IS NULL")
                    .firstOrNull { it.asLong(0) }
            assertEquals(1L, clientRows)
        }

    @Test
    fun `deleteDoc и save удаляют документ и пишут событие аудита`() =
        run {
            runTest {
                val clientId = newClient()
                val doc = clientDoc(insertUpload(), testDocName("scan.jpg"), Clock.System.now())
                run {
                    TestPostgres.db.transaction {
                        context(ctx) { (clients.byId(clientId) as ActiveClient).attachDoc(doc).save() }
                    }
                }

                run {
                    TestPostgres.db.transaction {
                        context(ctx) { (clients.byId(clientId) as ActiveClient).deleteDoc(doc.id).save() }
                    }
                }

                assertEquals(0L, countDocs(clientId))
                val auditTypes =
                    TestPostgres.db.sql("SELECT action_type FROM audit_logs WHERE entity_type = 'client_doc' AND entity_id = :id ORDER BY created_at")
                        .bind("id", doc.id)
                        .list { it.asString("action_type") }
                assertEquals(listOf("create", "delete"), auditTypes)
            }
        }

    /** Прикрепляет к клиенту [clientId] документ с файлом `scan.jpg` и возвращает его. */
    private suspend fun attachScan(clientId: ClientId): ClientDoc {
        val doc = clientDoc(insertUpload(), testDocName("scan.jpg"), Clock.System.now())
        run {
            TestPostgres.db.transaction {
                context(ctx) { (clients.byId(clientId) as ActiveClient).attachDoc(doc).save() }
            }
        }
        return doc
    }

    /** Переименовывает документ [docId] клиента [clientId] в [name]. */
    private suspend fun rename(clientId: ClientId, docId: ClientDocId, name: String) =
        run {
            TestPostgres.db.transaction {
                context(ctx) { (clients.byId(clientId) as ActiveClient).renameDoc(docId, testDocName(name)).save() }
            }
        }

    /** Типы событий аудита документа [docId] по порядку. */
    private suspend fun auditTypes(docId: ClientDocId): List<String> =
        run {
            TestPostgres.db.sql("SELECT action_type FROM audit_logs WHERE entity_type = 'client_doc' AND entity_id = :id ORDER BY created_at")
                .bind("id", docId)
                .list { it.asString("action_type") }
        }

    @Test
    fun `renameDoc и save меняют только название и пишут событие аудита`() =
        runTest {
            val clientId = newClient()
            val doc = attachScan(clientId)

            rename(clientId, doc.id, "Справка от врача")

            val saved = TestPostgres.db.transaction { context(ctx) { clients.byId(clientId) } }.docs.single()
            assertEquals("Справка от врача", saved.name.value)
            assertEquals(doc.uploadId, saved.uploadId)
            assertEquals(doc.createdAt.toEpochMilliseconds(), saved.createdAt.toEpochMilliseconds())
            assertEquals(listOf("create", "update"), auditTypes(doc.id))
        }

    @Test
    fun `renameDoc с тем же названием не пишет событие аудита`() =
        runTest {
            val clientId = newClient()
            val doc = attachScan(clientId)

            rename(clientId, doc.id, "scan.jpg")

            assertEquals(listOf("create"), auditTypes(doc.id))
        }

    @Test
    fun `renameDoc чужого документа возвращает DOC_NOT_FOUND`() =
        runTest {
            val clientId = newClient()
            val otherDoc = attachScan(newClient())
            attachScan(clientId)

            val error = assertFailsWith<AppError> { rename(clientId, otherDoc.id, "Договор") }
            assertEquals("DOC_NOT_FOUND", assertIs<CommonDomainError>(error).code)
            assertEquals(listOf("create"), auditTypes(otherDoc.id))
        }
}
