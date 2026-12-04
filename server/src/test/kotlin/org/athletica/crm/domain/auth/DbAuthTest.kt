package org.athletica.crm.domain.auth

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.security.PasswordHasher
import org.athletica.crm.security.UserNotFound
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class DbAuthTest {
    private val hasher = PasswordHasher()

    @Before
    fun setUp() = TestPostgres.truncate()

    /**
     * Вставляет организацию, пользователя и запись сотрудника напрямую через [TestPostgres.db].
     * Возвращает UUID созданного пользователя.
     */
    private suspend fun insertUser(
        login: String,
        password: String,
    ): UserId =
        run {
            val orgId = OrgId.new()
            val userId = UserId.new()
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId)
                .bind("name", login)
                .execute()
            TestPostgres.db
                .sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, :hash)")
                .bind("id", userId)
                .bind("login", login)
                .bind("hash", hasher.hash(password).value)
                .execute()
            TestPostgres.db
                .sql("INSERT INTO employees (user_id, org_id, name, is_owner) VALUES (:userId, :orgId, :name, true)")
                .bind("userId", userId)
                .bind("orgId", orgId)
                .bind("name", login)
                .execute()
            return userId
        }

    @Test
    fun `findById returns user when exists`() =
        runTest {
            val id = insertUser("user1", "pass")
            val result =
                run {
                    TestPostgres.db.transaction { TestPostgres.auth.userById(id, BranchId.new()) }
                }
            val user = result
            assertEquals("user1", user.username)
        }

    @Test
    fun `findById returns UserNotFound when user does not exist`() =
        runTest {
            val result =
                assertFailsWith<UserNotFound> {
                    TestPostgres.db.transaction {
                        TestPostgres.auth.userById(UserId.new(), BranchId.new())
                    }
                }
            result
        }

    private suspend fun availableBranches(username: String, password: String) =
        run {
            TestPostgres.db.transaction { TestPostgres.auth.availableBranches(username, password, Lang.RU, clientIp = null) }
        }

    @Test
    fun `availableBranches accepts correct credentials`() =
        runTest {
            insertUser("user2", "secret123")
            availableBranches("user2", "secret123")
        }

    @Test
    fun `availableBranches returns UserNotFound for wrong password`() =
        runTest {
            insertUser("user3", "correct_password")
            assertFailsWith<UserNotFound> { availableBranches("user3", "wrong_password") }
        }

    @Test
    fun `availableBranches returns UserNotFound for non-existent user`() =
        runTest {
            assertFailsWith<UserNotFound> { availableBranches("ghost_user", "any_password") }
        }

    /** Попытка входа [username] с паролем [password]; неверный пароль засчитывается отдельной транзакцией, как в маршруте. */
    private suspend fun attempt(username: String, password: String) {
        try {
            availableBranches(username, password)
        } catch (e: UserNotFound) {
            TestPostgres.db.transaction { TestPostgres.auth.recordFailedLogin(username) }
            throw e
        }
    }

    /** [times] неверных паролей для логина [username]. */
    private suspend fun failTimes(username: String, times: Int) = repeat(times) { assertFailsWith<UserNotFound> { attempt(username, "wrong_password") } }

    /** Сдвигает последнюю неудачу логина [username] в прошлое на [LOGIN_LOCK_DURATION] с запасом. */
    private suspend fun expireLock(username: String) {
        TestPostgres.db
            .sql("UPDATE login_failures SET last_failed_at = last_failed_at - interval '16 minutes' WHERE login = :login")
            .bind("login", username)
            .execute()
    }

    @Test
    fun `после 10 неверных паролей вход блокируется даже с верным паролем`() =
        runTest {
            insertUser("admin", "correct_password")
            failTimes("admin", MAX_FAILED_LOGINS)

            val error = assertFailsWith<CommonDomainError> { attempt("admin", "correct_password") }
            assertEquals("LOGIN_TEMPORARILY_LOCKED", error.code)
        }

    @Test
    fun `через 15 минут после блокировки вход проходит и обнуляет счётчик`() =
        runTest {
            insertUser("admin", "correct_password")
            failTimes("admin", MAX_FAILED_LOGINS)
            expireLock("admin")

            attempt("admin", "correct_password")

            failTimes("admin", MAX_FAILED_LOGINS - 1)
            attempt("admin", "correct_password")
        }

    @Test
    fun `успешный вход сбрасывает счётчик`() =
        runTest {
            insertUser("admin", "correct_password")
            failTimes("admin", 3)
            attempt("admin", "correct_password")

            failTimes("admin", MAX_FAILED_LOGINS - 1)
            attempt("admin", "correct_password")
        }

    @Test
    fun `несуществующий логин блокируется так же, как существующий`() =
        runTest {
            failTimes("nobody", MAX_FAILED_LOGINS)

            val error = assertFailsWith<CommonDomainError> { attempt("nobody", "any_password") }
            assertEquals("LOGIN_TEMPORARILY_LOCKED", error.code)
        }
}
