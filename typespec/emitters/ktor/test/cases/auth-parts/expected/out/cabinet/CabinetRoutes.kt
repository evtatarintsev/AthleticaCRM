import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.serialization.json.*
import models.*

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.cabinetRoutes(apis: CabinetApis) {
    authenticate("ClientJwt") {
        get("/api/me") {
            val result = apis.me.profile(call)
            call.respond(result)
        }
    }
    get("/api/terms") {
        val result = apis.me.terms(call)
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
