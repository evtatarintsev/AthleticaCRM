import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface AdminApi {
    suspend fun reset(call: RoutingCall)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.adminRoutes(api: AdminApi) {
    post("/admin/reset") {
        api.reset(call)
        call.respond(HttpStatusCode.NoContent)
    }
}
