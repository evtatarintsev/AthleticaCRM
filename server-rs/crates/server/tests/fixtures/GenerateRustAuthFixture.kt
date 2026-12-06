package org.athletica.crm

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.athletica.crm.core.auth.AuthenticatedUser
import org.athletica.crm.core.entityids.AuthSessionId
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientAppSessionId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.domain.auth.IssuedSession
import org.athletica.crm.domain.clientapp.auth.IssuedClientAppSession
import org.athletica.crm.security.ClientAppJwtConfig
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.security.PasswordHasher
import java.io.File
import kotlin.test.Test
import kotlin.uuid.Uuid

/**
 * Генератор `kotlin_auth.json` — токены, хеш пароля и пробельные символы `trim()`, выданные Kotlin-кодом.
 * Не входит в сборку: для перегенерации скопировать в `server/src/test/kotlin/org/athletica/crm/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.GenerateRustAuthFixture"` в `server/` и удалить копию.
 */
class GenerateRustAuthFixture {
    @Test
    fun generate() {
        val secret = "rust-fixture-jwt-secret-0123456789abcdef"
        val century = 100L * 365 * 24 * 60
        val user =
            object : AuthenticatedUser {
                override val id = UserId.new()
                override val orgId = OrgId.new()
                override val branchId = BranchId.new()
                override val employeeId = EmployeeId.new()
                override val username = "owner@example.com"
            }
        val sessionId = AuthSessionId.new()
        val accountId = ClientAppAccountId.new()
        val clientSession = IssuedClientAppSession(ClientAppSessionId.new(), Uuid.generateV7())
        val jwt = JwtConfig(secret, century, 3650)
        val clientJwt = ClientAppJwtConfig(secret, century, 3650)
        val password = "Пароль-123 secret"
        val json =
            buildJsonObject {
                put("jwtSecret", secret)
                put("userId", user.id.toString())
                put("orgId", user.orgId.toString())
                put("branchId", user.branchId.toString())
                put("employeeId", user.employeeId.toString())
                put("username", user.username)
                put("sessionId", sessionId.toString())
                put("employeeToken", jwt.makeAccessToken(user, sessionId))
                put("expiredEmployeeToken", JwtConfig(secret, -1, 1).makeAccessToken(user, sessionId))
                put("employeeRefreshToken", jwt.makeRefreshToken(user.id, user.branchId, IssuedSession(sessionId, Uuid.generateV7())))
                put("foreignEmployeeToken", JwtConfig("another-secret-0123456789abcdef0123", century, 1).makeAccessToken(user, sessionId))
                put("accountId", accountId.toString())
                put("clientSessionId", clientSession.id.toString())
                put("clientToken", clientJwt.accessToken(accountId, clientSession))
                put("clientRefreshToken", clientJwt.refreshToken(accountId, clientSession))
                put("password", password)
                put("passwordHash", PasswordHasher().hash(password).value)
                put(
                    "kotlinWhitespace",
                    buildJsonArray {
                        (0..0xFFFF).map { it.toChar() }.filter { it.isWhitespace() }.forEach { add(JsonPrimitive(it.code)) }
                    },
                )
            }
        File("../server-rs/crates/server/tests/fixtures/kotlin_auth.json")
            .writeText(Json { prettyPrint = true }.encodeToString(json) + "\n")
    }
}
