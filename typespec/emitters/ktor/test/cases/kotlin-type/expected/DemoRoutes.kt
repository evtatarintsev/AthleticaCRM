import com.example.Level
import com.example.ids.ClientId
import io.ktor.http.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.serialization.json.*
import models.*

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(apis: DemoApis) {
    post("/drawings") {
        val drawing = call.receive<Drawing>()
        apis.demo.draw(call, drawing)
        call.respond(HttpStatusCode.NoContent)
    }
    get("/clients/{id}") {
        val id = param("id", call.parameters["id"], { decodeJson<ClientId>(it) })
        val level = optParam("level", call.request.queryParameters["level"], { decodeJson<Level>(it) })
        val manager = optParam("x-manager", call.request.headers["x-manager"], { decodeJson<ClientId>(it) })
        val result = apis.demo.getClient(call, id, level, manager)
        call.respond(result)
    }
    post("/channels") {
        val channel = call.receive<Channel>()
        apis.demo.setChannel(call, channel)
        call.respond(HttpStatusCode.NoContent)
    }
}

private fun <T : Any> param(name: String, raw: String?, parse: (String) -> T?): T =
    optParam(name, raw ?: throw BadRequestException("Missing parameter $name"), parse)!!

private fun <T : Any> optParam(name: String, raw: String?, parse: (String) -> T?): T? =
    raw?.let { parse(it) ?: throw BadRequestException("Invalid parameter $name") }

// enum and @kotlinType query/path/header values go through the type's serializer, as in JSON
private inline fun <reified T> decodeJson(raw: String): T? =
    runCatching { Json.decodeFromJsonElement<T>(JsonPrimitive(raw)) }.getOrNull()
