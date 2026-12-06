package org.athletica.crm

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.athletica.crm.core.EmailAddress
import org.athletica.crm.core.Lang
import org.athletica.crm.core.PasswordHash
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.domain.EmployeeStub
import org.athletica.crm.domain.auth.EmailVerificationConfig
import org.athletica.crm.domain.employees.EmailEmployee
import org.athletica.crm.domain.mail.OrgEmails
import org.athletica.crm.domain.mail.registrationEmail
import org.athletica.crm.security.PasswordHasher
import org.athletica.crm.storage.Transaction
import org.athletica.infra.mail.Email
import java.io.File
import kotlin.test.Test

/**
 * Генератор `kotlin_section2.json` — совместимость раздела 2 с Kotlin: вердикты `PasswordHasher` по хешам Rust из
 * `rust_password_hashes.json`, письма доступа сотрудника и подтверждения email, ссылка подтверждения и снимок аудита
 * изменения сотрудника (`Json.encodeToString(Unit)`), выданные Kotlin-кодом.
 * Не входит в сборку: для перегенерации сначала обновить хеши Rust
 * (`cargo nextest run -p server --run-ignored only generate_rust_password_hashes` в `server-rs/`), затем скопировать
 * файл в `server/src/test/kotlin/org/athletica/crm/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.GenerateRustSection2Fixture"` в `server/` и удалить копию.
 */
class GenerateRustSection2Fixture {
    @Test
    fun generate() =
        runTest {
            val dir = File("../server-rs/crates/server/tests/fixtures")
            val rust = Json.parseToJsonElement(dir.resolve("rust_password_hashes.json").readText()).jsonObject
            val hashes = rust.getValue("hashes").jsonArray
            val hasher = PasswordHasher()

            val name = "Анна <O'Neil> & \"Ко\""
            val login = "anna+crm@example.com"
            val password = "p@ss <b>&"
            var access: Email? = null
            val orgEmails =
                object : OrgEmails {
                    context(ctx: RequestContext, tr: Transaction)
                    override suspend fun schedule(
                        to: List<EmailAddress>,
                        subject: String,
                        textBody: String,
                        htmlBody: String,
                    ) {
                        access = Email(
                            org.athletica.infra.mail.Subject(subject),
                            org.athletica.infra.mail.EmailTextBody(textBody),
                            org.athletica.infra.mail.EmailHtmlBody(htmlBody),
                            to,
                        )
                    }
                }
            val tx = object : Transaction {
                override fun sql(sql: String) = error("SQL не ожидается: $sql")
            }
            context(employeeContext(orgId = OrgId.new(), isOwner = true), tx) {
                EmailEmployee(EmployeeStub(name = name), orgEmails).invite(EmailAddress(login), password)
            }

            val publicUrl = "https://app.e2e.test/"
            val token = "Ab-_09xyz"
            val link = EmailVerificationConfig(publicUrl).confirmationLink(token)

            val json =
                buildJsonObject {
                    put("hashes", hashes)
                    putJsonArray("verdicts") {
                        hashes.forEach {
                            val entry = it.jsonObject
                            val plain = entry.getValue("password").jsonPrimitive.content
                            val hash = PasswordHash(entry.getValue("hash").jsonPrimitive.content)
                            add(
                                buildJsonObject {
                                    put("password", plain)
                                    put("right", hasher.verify(plain, hash))
                                    put("wrong", hasher.verify(plain + "x", hash))
                                },
                            )
                        }
                    }
                    put(
                        "accessEmail",
                        buildJsonObject {
                            put(
                                "input",
                                buildJsonObject {
                                    put("name", name)
                                    put("email", login)
                                    put("password", password)
                                },
                            )
                            put("email", checkNotNull(access).toJson())
                        },
                    )
                    put(
                        "registrationEmail",
                        buildJsonObject {
                            put(
                                "input",
                                buildJsonObject {
                                    put("publicUrl", publicUrl)
                                    put("token", token)
                                    put("name", name)
                                    put("email", login)
                                },
                            )
                            put("link", link)
                            put("ru", registrationEmail(EmailAddress(login), name, Lang.RU, link).toJson())
                            put("en", registrationEmail(EmailAddress(login), name, Lang.EN, link).toJson())
                        },
                    )
                    put("updateAuditData", Json.encodeToString(Unit))
                }
            val pretty = Json { prettyPrint = true }
            dir.resolve("kotlin_section2.json").writeText(pretty.encodeToString(JsonObject.serializer(), json) + "\n")
        }

    /** Письмо в виде фикстуры: тема, текст, HTML и адреса. */
    private fun Email.toJson() =
        buildJsonObject {
            put("subject", subject.value)
            put("text", text.value)
            put("html", html.value)
            putJsonArray("to") { to.forEach { add(it.value) } }
        }
}
