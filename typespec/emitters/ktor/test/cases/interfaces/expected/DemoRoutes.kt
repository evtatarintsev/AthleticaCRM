import io.ktor.http.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.serialization.json.*
import models.*

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(apis: DemoApis) {
    get("/health") {
        val result = apis.demo.health(call)
        call.respond(result)
    }
    post("/admin/reset") {
        apis.admin.reset(call)
        call.respond(HttpStatusCode.NoContent)
    }
    get("/notes") {
        val result = apis.clientNotes.list(call)
        call.respond(result)
    }
    get("/groups") {
        val result = apis.groups.list(call)
        call.respond(result)
    }
}

private fun <T : Any> param(name: String, raw: String?, parse: (String) -> T?): T =
    optParam(name, raw ?: throw BadRequestException("Missing parameter $name"), parse)!!

private fun <T : Any> optParam(name: String, raw: String?, parse: (String) -> T?): T? =
    raw?.let { parse(it) ?: throw BadRequestException("Invalid parameter $name") }

// enum and @kotlinType query/path/header values go through the type's serializer, as in JSON
private inline fun <reified T> decodeJson(raw: String): T? =
    runCatching { Json.decodeFromJsonElement<T>(JsonPrimitive(raw)) }.getOrNull()
