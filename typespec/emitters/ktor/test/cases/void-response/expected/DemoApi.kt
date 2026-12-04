import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*

interface DemoApi {
    suspend fun logout(call: RoutingCall)
    suspend fun startJob(call: RoutingCall)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(api: DemoApi) {
    post("/logout") {
        api.logout(call)
        call.respond(HttpStatusCode.OK, Unit)
    }
    post("/jobs") {
        api.startJob(call)
        call.respond(HttpStatusCode.Accepted, Unit)
    }
}
