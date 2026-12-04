package org.athletica.crm

import io.ktor.server.config.MapApplicationConfig
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertFailsWith

/** Проверка секретов при старте ([checkSecrets]): вне режима разработки значения по умолчанию не проходят. */
class CheckSecretsTest {
    /** Конфигурация с надёжными секретами, в которой [overrides] заменяет отдельные значения. */
    private fun config(vararg overrides: Pair<String, String>) =
        MapApplicationConfig(
            "jwt.secret" to "x".repeat(32),
            "minio.accessKey" to "athletica-server",
            "minio.secretKey" to "s3cr3t-s3cr3t",
            "yookassa.secretKey" to "live_key",
            *overrides,
        )

    /** Сообщение ошибки старта с конфигурацией [overrides]. */
    private fun failure(vararg overrides: Pair<String, String>): String = assertFailsWith<IllegalStateException> { checkSecrets(config(*overrides), developmentMode = false) }.message.orEmpty()

    @Test
    fun `надёжные секреты проходят`() = checkSecrets(config(), developmentMode = false)

    @Test
    fun `значения по умолчанию в режиме разработки проходят`() =
        checkSecrets(
            config("jwt.secret" to "dev-jwt-secret", "minio.accessKey" to "minio_access_key", "minio.secretKey" to "minio_secret_key", "yookassa.secretKey" to "test_secret_key"),
            developmentMode = true,
        )

    @Test
    fun `вне режима разработки дефолтные и короткие секреты останавливают старт с именем переменной`() {
        assertContains(failure("jwt.secret" to "dev-jwt-secret"), "JWT_SECRET")
        assertContains(failure("jwt.secret" to "short"), "JWT_SECRET")
        assertContains(failure("minio.accessKey" to "minio_access_key"), "MINIO_ACCESS_KEY")
        assertContains(failure("minio.secretKey" to "minio_secret_key"), "MINIO_SECRET_KEY")
        assertContains(failure("yookassa.secretKey" to "test_secret_key"), "YOOKASSA_SECRET_KEY")
        assertContains(failure("yookassa.secretKey" to ""), "YOOKASSA_SECRET_KEY")
    }
}
