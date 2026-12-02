import io.ktor.http.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.serialization.json.*
import models.*

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(apis: DemoApis) {
    get("/pets") {
        val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull)
        val result = apis.pets.list(call, limit)
        call.respond(result)
    }
    get("/pets/{id}") {
        val id = param("id", call.parameters["id"], String::toLongOrNull)
        val traceId = param("x-trace-id", call.request.headers["x-trace-id"], { it })
        val result = apis.pets.read(call, id, traceId)
        call.respond(result)
    }
    post("/pets") {
        val pet = call.receive<Pet>()
        val result = apis.pets.create(call, pet)
        call.respond(result)
    }
    delete("/pets/{id}") {
        val id = param("id", call.parameters["id"], String::toLongOrNull)
        apis.pets.delete(call, id)
        call.respond(HttpStatusCode.NoContent)
    }
    get("/goods") {
        val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull)
        val result = apis.smth.list(call, limit)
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
