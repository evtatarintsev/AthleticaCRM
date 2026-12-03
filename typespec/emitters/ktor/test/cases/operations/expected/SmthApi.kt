import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface SmthApi {
    suspend fun list(call: RoutingCall, limit: Int?): List<Good>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.smthRoutes(api: SmthApi) {
    get("/goods") {
        val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull)
        val result = api.list(call, limit)
        call.respond(result)
    }
}
