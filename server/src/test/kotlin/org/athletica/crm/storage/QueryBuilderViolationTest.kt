package org.athletica.crm.storage

import io.r2dbc.spi.R2dbcException
import kotlinx.coroutines.runBlocking
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.uuid.Uuid

/** Проверяет перевод нарушений ограничений в ошибки [QueryBuilder]. */
class QueryBuilderViolationTest {
    @BeforeTest
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Вставляет пользователя с логином [login]; [mapped] — переводить ли дубль логина в доменную ошибку. */
    private suspend fun insertUser(login: String, mapped: Boolean): Long =
        run {
            val query =
                TestPostgres.db
                    .sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, 'hash')")
                    .bind("id", Uuid.generateV7())
                    .bind("login", login)
            if (mapped) {
                query.onViolation("users_login_key") { CommonDomainError("LOGIN_TAKEN", "Логин занят") }
            }
            query.execute()
        }

    @Test
    fun `зарегистрированное нарушение становится доменной ошибкой`() =
        runBlocking {
            insertUser("a@example.com", mapped = true)

            val error = assertFailsWith<AppError> { insertUser("a@example.com", mapped = true) }

            assertEquals(CommonDomainError("LOGIN_TAKEN", "Логин занят"), error)
        }

    @Test
    fun `незарегистрированное нарушение становится ConstraintViolation с именем ограничения`() =
        runBlocking {
            insertUser("a@example.com", mapped = false)

            val error = assertFailsWith<AppError> { insertUser("a@example.com", mapped = false) }

            assertEquals("users_login_key", assertIs<ConstraintViolation>(error).constraint)
        }

    @Test
    fun `отвергнутое значение становится InvalidValue`() =
        runBlocking {
            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db.sql("SELECT CAST(:value AS timestamptz) AS t").bind("value", "").list { _ -> Unit }
                }

            assertEquals("INVALID_VALUE", assertIs<InvalidValue>(error).code)
        }

    @Test
    fun `ошибка данных самого запроса не становится InvalidValue`() =
        runBlocking {
            val error = assertFailsWith<Exception> { TestPostgres.db.sql("SELECT 1 / 0 AS v").list { _ -> Unit } }

            assertIs<R2dbcException>(error)

            Unit
        }

    @Test
    fun `неизвестный базе часовой пояс организации нарушает ck_organizations_timezone`() =
        runBlocking {
            val error =
                assertFailsWith<AppError> {
                    TestPostgres.db
                        .sql("INSERT INTO organizations (id, name, timezone) VALUES (:id, 'Org', 'Mars/Olympus')")
                        .bind("id", Uuid.generateV7())
                        .execute()
                }

            assertEquals("ck_organizations_timezone", assertIs<ConstraintViolation>(error).constraint)
        }
}
