package org.athletica.crm.usecases.upload

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestMinio
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.OrgId
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** Как хранилище отдаёт загруженный файл по подписанной ссылке в зависимости от объявленного типа (openspec file-storage). */
class StoredUploadTest {
    /** Ответ хранилища на подписанную ссылку файла [name] с типом [contentType]. */
    private suspend fun served(name: String, contentType: String): HttpResponse<ByteArray> {
        val stored = context(TestMinio.minioService) { storedUpload(OrgId.new(), "<html><script>alert(1)</script></html>".toByteArray(), name, contentType, Lang.RU) }
        assertEquals(contentType, stored.contentType)
        val url = stored.toResponse(TestMinio.minioService).url
        return HttpClient.newHttpClient().send(HttpRequest.newBuilder(URI(url)).GET().build(), HttpResponse.BodyHandlers.ofByteArray())
    }

    @Test
    fun `HTML, SVG и подменённый тип отдаются на скачивание`() =
        runTest {
            listOf("page.html" to "text/html", "logo.svg" to "image/svg+xml", "note.txt" to "text/plain").forEach { (name, type) ->
                val response = served(name, type)
                assertEquals(200, response.statusCode(), name)
                assertEquals("attachment; filename=\"$name\"", response.headers().firstValue("Content-Disposition").orElse(null), name)
                assertEquals("application/octet-stream", response.headers().firstValue("Content-Type").orElse(null), name)
            }
        }

    @Test
    fun `фото открывается в браузере`() =
        runTest {
            val response = served("photo.jpg", "image/jpeg")
            assertEquals(200, response.statusCode())
            assertNull(response.headers().firstValue("Content-Disposition").orElse(null))
            assertEquals("image/jpeg", response.headers().firstValue("Content-Type").orElse(null))
        }
}
