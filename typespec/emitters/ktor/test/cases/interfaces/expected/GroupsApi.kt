import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface GroupsApi {
    suspend fun list(call: RoutingCall): List<String>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.groupsRoutes(api: GroupsApi) {
    get("/groups") {
        val result = api.list(call)
        call.respond(result)
    }
}
