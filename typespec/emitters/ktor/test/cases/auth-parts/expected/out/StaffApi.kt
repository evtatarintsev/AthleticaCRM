import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface StaffApi {
    suspend fun ping(call: RoutingCall, limit: Int)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.staffRoutes(api: StaffApi) {
    authenticate("StaffJwt") {
        get("/api/ping") {
            val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull) ?: 50
            api.ping(call, limit)
            call.respond(HttpStatusCode.NoContent)
        }
    }
}
