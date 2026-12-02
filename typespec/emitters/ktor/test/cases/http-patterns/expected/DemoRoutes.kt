import io.ktor.http.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.*
import models.*

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(apis: DemoApis) {
    get("/api/events") {
        val filter = optParam("filter", call.request.queryParameters["filter"], { decodeJson<Filter>(it) })
        val since = optParam("since", call.request.queryParameters["since"], { runCatching { LocalDate.parse(it) }.getOrNull() })
        val result = apis.crm.events(call, filter, since)
        call.respond(result)
    }
    post("/api/events") {
        val body = call.receive<Event>()
        val result = apis.crm.addEvent(call, body)
        call.respond(HttpStatusCode.Created, result)
    }
    post("/api/change") {
        val body = call.receive<Change>()
        apis.crm.change(call, body)
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/export") {
        val result = apis.crm.export(call)
        call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
    }
    post("/api/upload") {
        val result = apis.crm.upload(call)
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
