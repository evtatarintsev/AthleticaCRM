package org.athletica.crm

import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpStatusCode
import io.ktor.server.routing.get
import io.ktor.server.routing.routing
import io.ktor.server.testing.testApplication
import org.athletica.crm.api.appJson
import org.athletica.crm.api.generated.models.ErrorResponse
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import kotlin.test.Test
import kotlin.test.assertEquals

/** Ответы общего обработчика ошибок `StatusPages` на исключения маршрута. */
class StatusPagesTest {
    private val di = testDi()

    /** Ответ сервера на маршрут, который бросает [error]. */
    private fun response(error: Throwable): Pair<HttpStatusCode, String> {
        var result: Pair<HttpStatusCode, String>? = null
        testApplication {
            application {
                context(di) { configureServer() }
                routing { get("/test/failure") { throw error } }
            }
            val response = client.get("/test/failure")
            result = response.status to response.bodyAsText()
        }
        return checkNotNull(result)
    }

    @Test
    fun `доменная ошибка — 400 с кодом и сообщением`() {
        val (status, body) = response(CommonDomainError("GROUP_NOT_FOUND", "Группа не найдена"))
        assertEquals(HttpStatusCode.BadRequest, status)
        assertEquals(ErrorResponse("GROUP_NOT_FOUND", "Группа не найдена"), appJson.decodeFromString<ErrorResponse>(body))
    }

    @Test
    fun `прочая AppError — 500 INTERNAL_ERROR без подробностей`() {
        val (status, body) = response(AppError("DB_DOWN", "connection refused"))
        assertEquals(HttpStatusCode.InternalServerError, status)
        assertEquals("INTERNAL_ERROR", appJson.decodeFromString<ErrorResponse>(body).code)
    }
}
