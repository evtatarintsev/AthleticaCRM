import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface DemoApi {
    suspend fun health(call: RoutingCall): String
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(api: DemoApi) {
    get("/health") {
        val result = api.health(call)
        call.respond(result)
    }
}
