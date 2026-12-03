import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface ClientNotesApi {
    suspend fun list(call: RoutingCall): List<Note>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientNotesRoutes(api: ClientNotesApi) {
    get("/notes") {
        val result = api.list(call)
        call.respond(result)
    }
}
