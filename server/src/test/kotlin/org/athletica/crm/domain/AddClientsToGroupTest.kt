package org.athletica.crm.domain

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.domain.enrollments.DbEnrollments
import org.athletica.crm.domain.enrollments.addToGroups
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asUuid
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock
import kotlin.uuid.Uuid

class AddClientsToGroupTest {
    private val userId = UserId.new()
    private val enrollments = DbEnrollments(Clock.System)

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db
                .sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId)
                .bind("login", "${userId.value}@example.com")
                .bind("hash", "hash")
                .execute()
        }
    }

    private suspend fun insertOrg(name: String = "Test Org"): Uuid =
        run {
            val orgId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId)
                .bind("name", name)
                .execute()
            return orgId
        }

    private suspend fun insertClient(orgId: Uuid, name: String = "Клиент"): ClientId =
        run {
            val clientId = ClientId.new()
            TestPostgres.db
                .sql("INSERT INTO clients (id, org_id, name, gender) VALUES (:id, :orgId, :name, 'MALE'::gender)")
                .bind("id", clientId)
                .bind("orgId", orgId)
                .bind("name", name)
                .execute()
            return clientId
        }

    private suspend fun ensureBranch(orgId: Uuid): Uuid =
        run {
            val existing =
                TestPostgres.db
                    .sql("SELECT id FROM branches WHERE org_id = :orgId LIMIT 1")
                    .bind("orgId", orgId)
                    .firstOrNull { it.asUuid("id") }
            if (existing != null) return existing
            val branchId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO branches (id, org_id, name) VALUES (:id, :orgId, :name)")
                .bind("id", branchId)
                .bind("orgId", orgId)
                .bind("name", "Основной")
                .execute()
            return branchId
        }

    private suspend fun insertGroup(orgId: Uuid, name: String = "Группа"): GroupId =
        run {
            val groupId = GroupId.new()
            val branchId = ensureBranch(orgId)
            TestPostgres.db
                .sql("INSERT INTO groups (id, org_id, name, branch_id) VALUES (:id, :orgId, :name, :branchId)")
                .bind("id", groupId)
                .bind("orgId", orgId)
                .bind("name", name)
                .bind("branchId", branchId)
                .execute()
            return groupId
        }

    private suspend fun activeEnrollmentCount(clientId: ClientId, groupId: GroupId): Long =
        run {
            TestPostgres.db
                .sql("SELECT COUNT(*) FROM enrollments WHERE client_id = :clientId AND group_id = :groupId AND left_at IS NULL")
                .bind("clientId", clientId)
                .bind("groupId", groupId)
                .firstOrNull { row -> row.asLong(0) }
                ?: 0L
        }

    private fun ctx(orgId: Uuid) =
        employeeContext(
            lang = Lang.EN,
            userId = userId,
            orgId = OrgId(orgId),
            branchId = BranchId.new(),
            employeeId = EmployeeId.new(),
            username = "user@example.com",
            clientIp = "127.0.0.1",
            currency = Currency.RUB,
            permissions = EmployeePermission(),
        )

    @Test
    fun `add добавляет клиента в группу`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)
            val groupId = insertGroup(orgId)

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.add(groupId, listOf(clientId))
                    }
                }
            }

            assertEquals(1L, activeEnrollmentCount(clientId, groupId))
        }

    @Test
    fun `add добавляет нескольких клиентов в группу`() =
        runTest {
            val orgId = insertOrg()
            val clientId1 = insertClient(orgId, "Клиент 1")
            val clientId2 = insertClient(orgId, "Клиент 2")
            val clientId3 = insertClient(orgId, "Клиент 3")
            val groupId = insertGroup(orgId)

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.add(groupId, listOf(clientId1, clientId2, clientId3))
                    }
                }
            }

            assertEquals(1L, activeEnrollmentCount(clientId1, groupId))
            assertEquals(1L, activeEnrollmentCount(clientId2, groupId))
            assertEquals(1L, activeEnrollmentCount(clientId3, groupId))
        }

    @Test
    fun `add идемпотентен — повторное добавление не создаёт дубликат`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)
            val groupId = insertGroup(orgId)

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.add(groupId, listOf(clientId))
                        enrollments.add(groupId, listOf(clientId))
                    }
                }
            }

            assertEquals(1L, activeEnrollmentCount(clientId, groupId))
        }

    @Test
    fun `remove деактивирует участие клиента`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)
            val groupId = insertGroup(orgId)

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.add(groupId, listOf(clientId))
                        enrollments.remove(groupId, listOf(clientId))
                    }
                }
            }

            assertEquals(0L, activeEnrollmentCount(clientId, groupId))
        }

    @Test
    fun `повторная запись после выхода создаёт новый период`() =
        run {
            runTest {
                val orgId = insertOrg()
                val clientId = insertClient(orgId)
                val groupId = insertGroup(orgId)

                run {
                    TestPostgres.db.transaction {
                        context(ctx(orgId)) {
                            enrollments.add(groupId, listOf(clientId))
                            enrollments.remove(groupId, listOf(clientId))
                            enrollments.add(groupId, listOf(clientId))
                        }
                    }
                }

                assertEquals(1L, activeEnrollmentCount(clientId, groupId))
                val totalCount =
                    TestPostgres.db
                        .sql("SELECT COUNT(*) FROM enrollments WHERE client_id = :c AND group_id = :g")
                        .bind("c", clientId)
                        .bind("g", groupId)
                        .firstOrNull { row -> row.asLong(0) } ?: 0L
                assertEquals(2L, totalCount)
            }
        }

    @Test
    fun `add возвращает ошибку если группа не найдена`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)

            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx(orgId)) {
                            enrollments.add(GroupId.new(), listOf(clientId))
                        }
                    }
                }
            assertEquals("GROUP_NOT_FOUND", (error as CommonDomainError).code)
        }

    @Test
    fun `add не добавляет в группу чужой организации`() =
        runTest {
            val orgId1 = insertOrg("Org 1")
            val orgId2 = insertOrg("Org 2")
            val clientId = insertClient(orgId1)
            val foreignGroupId = insertGroup(orgId2)

            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx(orgId1)) {
                            enrollments.add(foreignGroupId, listOf(clientId))
                        }
                    }
                }
            assertEquals("GROUP_NOT_FOUND", (error as CommonDomainError).code)
            assertEquals(0L, activeEnrollmentCount(clientId, foreignGroupId))
        }

    @Test
    fun `add не записывает клиента чужой организации`() =
        runTest {
            val orgId1 = insertOrg("Org 1")
            val orgId2 = insertOrg("Org 2")
            val ownClientId = insertClient(orgId1)
            val foreignClientId = insertClient(orgId2)
            val groupId = insertGroup(orgId1)

            val error =
                assertFailsWith<CommonDomainError> {
                    TestPostgres.db.transaction {
                        context(ctx(orgId1)) {
                            enrollments.add(groupId, listOf(ownClientId, foreignClientId))
                        }
                    }
                }
            assertEquals("CLIENT_NOT_FOUND", error.code)
            assertEquals(0L, activeEnrollmentCount(ownClientId, groupId))
            assertEquals(0L, activeEnrollmentCount(foreignClientId, groupId))
        }

    @Test
    fun `addToGroups не записывает клиента чужой организации`() =
        runTest {
            val orgId1 = insertOrg("Org 1")
            val orgId2 = insertOrg("Org 2")
            val foreignClientId = insertClient(orgId2)
            val groupId = insertGroup(orgId1)

            val error =
                assertFailsWith<CommonDomainError> {
                    TestPostgres.db.transaction {
                        context(ctx(orgId1)) {
                            enrollments.addToGroups(foreignClientId, listOf(groupId))
                        }
                    }
                }
            assertEquals("CLIENT_NOT_FOUND", error.code)
            assertEquals(0L, activeEnrollmentCount(foreignClientId, groupId))
        }

    @Test
    fun `addToGroups записывает клиента в несколько групп`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)
            val groupId1 = insertGroup(orgId, "Группа 1")
            val groupId2 = insertGroup(orgId, "Группа 2")

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.addToGroups(clientId, listOf(groupId1, groupId2))
                    }
                }
            }

            assertEquals(1L, activeEnrollmentCount(clientId, groupId1))
            assertEquals(1L, activeEnrollmentCount(clientId, groupId2))
        }

    @Test
    fun `addToGroups при ошибке на одной группе не записывает ни в одну`() =
        runTest {
            val orgId1 = insertOrg("Org 1")
            val orgId2 = insertOrg("Org 2")
            val clientId = insertClient(orgId1)
            val ownGroupId = insertGroup(orgId1)
            val foreignGroupId = insertGroup(orgId2)

            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx(orgId1)) {
                            enrollments.addToGroups(clientId, listOf(ownGroupId, foreignGroupId))
                        }
                    }
                }
            assertEquals("GROUP_NOT_FOUND", (error as CommonDomainError).code)
            assertEquals(0L, activeEnrollmentCount(clientId, ownGroupId))
            assertEquals(0L, activeEnrollmentCount(clientId, foreignGroupId))
        }

    @Test
    fun `activeIn возвращает клиентов активных в периоде`() =
        runTest {
            val orgId = insertOrg()
            val clientId = insertClient(orgId)
            val groupId = insertGroup(orgId)

            run {
                TestPostgres.db.transaction {
                    context(ctx(orgId)) {
                        enrollments.add(groupId, listOf(clientId))
                    }
                }
            }

            val result =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(orgId)) {
                            enrollments.activeIn(groupId, LocalDate(2000, 1, 1), LocalDate(2099, 12, 31))
                        }
                    }
                }

            assertEquals(1, result.size)
            assertEquals(clientId, result.first().clientId)
        }
}
