package org.athletica.crm.usecases.clients.import

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestMinio
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.ClientImportCommitRequest
import org.athletica.crm.api.generated.models.ClientImportCommitResponse
import org.athletica.crm.api.generated.models.ColumnMapping
import org.athletica.crm.api.generated.models.ImportTargetBalance
import org.athletica.crm.api.generated.models.ImportTargetBirthday
import org.athletica.crm.api.generated.models.ImportTargetCustomField
import org.athletica.crm.api.generated.models.ImportTargetLeadSource
import org.athletica.crm.api.generated.models.ImportTargetName
import org.athletica.crm.api.generated.models.LeadSourceActionCreateNew
import org.athletica.crm.api.generated.models.LeadSourceActionUseExisting
import org.athletica.crm.core.Gender
import org.athletica.crm.core.Lang
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.core.customfields.CustomFieldKey
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.permissions.UserPermission.CAN_MANAGE_FINANCE
import org.athletica.crm.domain.clients.DbClients
import org.athletica.crm.domain.customfields.CLIENT_CUSTOM_FIELD_ENTITY_TYPE
import org.athletica.crm.domain.customfields.DbCustomFieldDefinitions
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.domain.leadSource.DbLeadSources
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asDouble
import org.athletica.crm.storage.asString
import org.athletica.crm.testClientPayments
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.uuid.Uuid

class ImportClientsCommitTest {
    @Before
    fun setUp() = TestPostgres.truncate()

    private data class TestOrg(val orgId: Uuid, val userId: Uuid, val employeeId: Uuid)

    private suspend fun setupOrg(): TestOrg =
        run {
            val orgId = Uuid.generateV7()
            val userId = Uuid.generateV7()
            val employeeId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId)
                .bind("name", "Test Org")
                .execute()
            TestPostgres.db
                .sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId)
                .bind("login", "import-user-$userId@example.com")
                .bind("hash", "x")
                .execute()
            TestPostgres.db
                .sql(
                    """
                    INSERT INTO employees (id, user_id, org_id, name, is_owner)
                    VALUES (:id, :userId, :orgId, :name, true)
                    """.trimIndent(),
                ).bind("id", employeeId)
                .bind("userId", userId)
                .bind("orgId", orgId)
                .bind("name", "Test Owner")
                .execute()
            return TestOrg(orgId, userId, employeeId)
        }

    private suspend fun uploadCsv(
        org: TestOrg,
        content: String,
        filename: String = "clients.csv",
    ): UploadId =
        run {
            val uploadId = UploadId.new()
            val objectKey = "${org.orgId}/$uploadId/$filename"
            val bytes = content.toByteArray(Charsets.UTF_8)
            TestMinio.minioService.uploadObject(objectKey, bytes.inputStream(), bytes.size.toLong(), "text/csv")
            TestPostgres.db
                .sql(
                    """
                    INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
                    VALUES (:id, :orgId, :uploadedBy, :objectKey, :originalName, :contentType, :sizeBytes)
                    """.trimIndent(),
                ).bind("id", uploadId)
                .bind("orgId", org.orgId)
                .bind("uploadedBy", org.userId)
                .bind("objectKey", objectKey)
                .bind("originalName", filename)
                .bind("contentType", "text/csv")
                .bind("sizeBytes", bytes.size.toLong())
                .execute()
            return uploadId
        }

    private fun ctx(
        org: TestOrg,
        permissions: EmployeePermission = EmployeePermission(emptyList(), setOf(CAN_MANAGE_FINANCE), emptySet()),
    ) = employeeContext(
        lang = Lang.EN,
        userId = UserId(org.userId),
        orgId = OrgId(org.orgId),
        branchId = BranchId.new(),
        employeeId = EmployeeId(org.employeeId),
        username = "user@example.com",
        clientIp = "127.0.0.1",
        currency = Currency.RUB,
        permissions = permissions,
    )

    private suspend fun runImport(
        org: TestOrg,
        request: ClientImportCommitRequest,
        permissions: EmployeePermission = EmployeePermission(emptyList(), setOf(CAN_MANAGE_FINANCE), emptySet()),
    ): ClientImportCommitResponse =
        run {
            context(TestPostgres.db, TestMinio.minioService, ctx(org, permissions)) {
                importClientsCommit(
                    request = request,
                    clients = DbClients(),
                    balances = testClientPayments(),
                    leadSources = DbLeadSources(),
                    definitions = DbCustomFieldDefinitions(),
                )
            }
        }

    @Test
    fun `вариант вне списка одинаково отклоняется при создании и в обоих режимах импорта`() =
        run {
            runTest {
                val org = setupOrg()
                val key = CustomFieldKey.from("sport")
                val definitions = DbCustomFieldDefinitions()
                val actor = ctx(org)
                TestPostgres.db.transaction {
                    context(actor) {
                        definitions.saveAll(
                            CLIENT_CUSTOM_FIELD_ENTITY_TYPE,
                            listOf(CustomFieldDefinition.Select(key, "Спорт", options = listOf("Йога"))),
                        )
                    }
                }
                val created =
                    assertFailsWith<AppError> {
                        TestPostgres.db.transaction {
                            context(actor) {
                                DbClients().new(
                                    ClientId.new(), testName("Иван"), null, null, Gender.MALE,
                                    customFields = listOf(CustomFieldValue.Select(key, "Танцы")),
                                )
                            }
                        }
                    }
                val code = created.code
                assertEquals("CUSTOM_FIELD_INVALID_OPTION", code)
                val upload = uploadCsv(org, "ФИО;Спорт\nИван;Танцы\n")
                val request =
                    ClientImportCommitRequest(
                        uploadId = upload,
                        columnMapping = listOf(ColumnMapping("ФИО", ImportTargetName), ColumnMapping("Спорт", ImportTargetCustomField(key))),
                        defaultGender = Gender.MALE,
                        dryRun = true,
                    )
                for (dryRun in listOf(true, false)) {
                    val result = runImport(org, request.copy(dryRun = dryRun))
                    assertEquals(0, result.imported)
                    assertEquals(code, result.rows.single().errors.single().substringBefore(':'))
                }
            }
        }

    @Test
    fun `dryRun не пишет клиентов в БД`() =
        run {
            runTest {
                val org = setupOrg()
                val uploadId =
                    uploadCsv(
                        org,
                        """
                        ФИО;Дата рождения
                        Иванов Иван;15.11.2019
                        Петров Пётр;
                        """.trimIndent(),
                    )
                val response =
                    runImport(
                        org = org,
                        request =
                            ClientImportCommitRequest(
                                uploadId = uploadId,
                                columnMapping =
                                    listOf(
                                        ColumnMapping("ФИО", ImportTargetName),
                                        ColumnMapping("Дата рождения", ImportTargetBirthday),
                                    ),
                                defaultGender = Gender.MALE,
                                dryRun = true,
                            ),
                    )
                val result = response
                assertEquals(2, result.totalRows)
                assertEquals(2, result.imported)
                assertEquals(0, result.skipped)

                val count =
                    TestPostgres.db
                        .sql("SELECT COUNT(*)::text as c FROM clients WHERE org_id = :orgId")
                        .bind("orgId", org.orgId)
                        .firstOrNull { it.asString("c") }
                assertEquals("0", count)
            }
        }

    @Test
    fun `создаёт клиентов и баланс по admin_credit, отрицательный → admin_debit`() =
        run {
            runTest {
                val org = setupOrg()
                val uploadId =
                    uploadCsv(
                        org,
                        """
                        ФИО;Баланс
                        Иванов;3056.00
                        Петров;-266.00
                        Сидоров;
                        """.trimIndent(),
                    )
                val response =
                    runImport(
                        org = org,
                        request =
                            ClientImportCommitRequest(
                                uploadId = uploadId,
                                columnMapping =
                                    listOf(
                                        ColumnMapping("ФИО", ImportTargetName),
                                        ColumnMapping("Баланс", ImportTargetBalance),
                                    ),
                                defaultGender = Gender.MALE,
                                dryRun = false,
                            ),
                    )
                val result = response
                assertEquals(3, result.imported)

                val ivanovBalance =
                    TestPostgres.db
                        .sql(
                            """
                            SELECT -j.amount AS amount, t.kind AS operation_type
                            FROM ledger_postings j
                            JOIN ledger_accounts a ON a.id = j.account_id AND a.kind = 'advance'
                            JOIN ledger_transactions t ON t.id = j.transaction_id
                            JOIN clients c ON c.id = a.client_id
                            WHERE c.name = :name AND c.org_id = :orgId
                            """.trimIndent(),
                        ).bind("name", "Иванов")
                        .bind("orgId", org.orgId)
                        .firstOrNull { row ->
                            row.asDouble("amount") to row.asString("operation_type")
                        }
                assertEquals(3056.0 to "adjustment", ivanovBalance)

                val petrovBalance =
                    TestPostgres.db
                        .sql(
                            """
                            SELECT -j.amount AS amount, t.kind AS operation_type
                            FROM ledger_postings j
                            JOIN ledger_accounts a ON a.id = j.account_id AND a.kind = 'advance'
                            JOIN ledger_transactions t ON t.id = j.transaction_id
                            JOIN clients c ON c.id = a.client_id
                            WHERE c.name = :name AND c.org_id = :orgId
                            """.trimIndent(),
                        ).bind("name", "Петров")
                        .bind("orgId", org.orgId)
                        .firstOrNull { row ->
                            row.asDouble("amount") to row.asString("operation_type")
                        }
                assertEquals(-266.0 to "adjustment", petrovBalance)

                val sidorovJournalCount =
                    TestPostgres.db
                        .sql(
                            """
                            SELECT COUNT(*)::text as c
                            FROM ledger_postings j
                            JOIN ledger_accounts a ON a.id = j.account_id AND a.kind = 'advance'
                            JOIN clients c ON c.id = a.client_id
                            WHERE c.name = :name
                            """.trimIndent(),
                        ).bind("name", "Сидоров")
                        .firstOrNull { it.asString("c") }
                assertEquals("0", sidorovJournalCount)
            }
        }

    @Test
    fun `колонка баланса без права управления финансами отклоняет импорт целиком`() =
        run {
            runTest {
                val org = setupOrg()
                val uploadId = uploadCsv(org, "ФИО;Баланс\nИванов;3056.00")
                val response =
                    assertFailsWith<AppError> {
                        runImport(
                            org = org,
                            request =
                                ClientImportCommitRequest(
                                    uploadId = uploadId,
                                    columnMapping = listOf(ColumnMapping("ФИО", ImportTargetName), ColumnMapping("Баланс", ImportTargetBalance)),
                                    defaultGender = Gender.MALE,
                                    dryRun = false,
                                ),
                            permissions = EmployeePermission(emptyList(), emptySet(), emptySet()),
                        )
                    }
                assertEquals("PERMISSION_DENIED", response.code)
                val clients =
                    TestPostgres.db.sql("SELECT COUNT(*)::text AS c FROM clients WHERE org_id = :orgId")
                        .bind("orgId", org.orgId).firstOrNull { it.asString("c") }
                assertEquals("0", clients)
            }
        }

    @Test
    fun `строка без имени попадает в ERROR, остальные импортируются`() =
        runTest {
            val org = setupOrg()
            val uploadId =
                uploadCsv(
                    org,
                    """
                    ФИО

                    Хороший Клиент
                    """.trimIndent() + "\n",
                )
            val response =
                runImport(
                    org = org,
                    request =
                        ClientImportCommitRequest(
                            uploadId = uploadId,
                            columnMapping = listOf(ColumnMapping("ФИО", ImportTargetName)),
                            defaultGender = Gender.MALE,
                            dryRun = false,
                        ),
                )
            val result = response
            assertEquals(1, result.imported)
        }

    @Test
    fun `создаёт новые LeadSource через CreateNew и привязывает клиентов`() =
        run {
            runTest {
                val org = setupOrg()
                val uploadId =
                    uploadCsv(
                        org,
                        """
                        ФИО;Источник
                        Иванов;Инстаграм
                        Петров;Инстаграм
                        """.trimIndent(),
                    )
                val response =
                    runImport(
                        org = org,
                        request =
                            ClientImportCommitRequest(
                                uploadId = uploadId,
                                columnMapping =
                                    listOf(
                                        ColumnMapping("ФИО", ImportTargetName),
                                        ColumnMapping("Источник", ImportTargetLeadSource),
                                    ),
                                defaultGender = Gender.MALE,
                                leadSourceMapping = mapOf("Инстаграм" to LeadSourceActionCreateNew(testName("Инстаграм"))),
                                dryRun = false,
                            ),
                    )
                val result = response
                assertEquals(2, result.imported)
                assertEquals(1, result.createdLeadSources.size)
                assertEquals("Инстаграм", result.createdLeadSources[0].name)

                val sourceCount =
                    TestPostgres.db
                        .sql(
                            """
                            SELECT COUNT(*)::text as c
                            FROM clients
                            WHERE org_id = :orgId AND lead_source_id IS NOT NULL
                            """.trimIndent(),
                        ).bind("orgId", org.orgId)
                        .firstOrNull { it.asString("c") }
                assertEquals("2", sourceCount)
            }
        }

    @Test
    fun `UseExisting с источником другой организации — ошибка строки, клиент не создаётся`() =
        runTest {
            val org = setupOrg()
            val foreign = setupOrg()
            val foreignSource = LeadSourceId.new()
            TestPostgres.db.sql("INSERT INTO lead_sources (id, org_id, name) VALUES (:id, :orgId, 'Чужой')")
                .bind("id", foreignSource).bind("orgId", foreign.orgId).execute()
            val uploadId = uploadCsv(org, "ФИО;Источник\nИванов;Сарафан")

            val response =
                runImport(
                    org = org,
                    request =
                        ClientImportCommitRequest(
                            uploadId = uploadId,
                            columnMapping = listOf(ColumnMapping("ФИО", ImportTargetName), ColumnMapping("Источник", ImportTargetLeadSource)),
                            defaultGender = Gender.MALE,
                            leadSourceMapping = mapOf("Сарафан" to LeadSourceActionUseExisting(foreignSource)),
                            dryRun = false,
                        ),
                )

            assertEquals(0, response.imported)
            assertEquals(listOf("Lead source not found"), response.rows.single().errors)
            val clients = TestPostgres.db.sql("SELECT COUNT(*)::text AS c FROM clients").firstOrNull { it.asString("c") }
            assertEquals("0", clients)
        }
}
