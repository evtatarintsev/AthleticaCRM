import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

/** Client operations. */
interface ClientsApi {
    /** Lists active clients. */
    suspend fun list(call: RoutingCall, level: Level?): List<Client>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientsRoutes(api: ClientsApi) {
    get("/clients") {
        val level = optParam("level", call.request.queryParameters["level"], { decodeJson<Level>(it) })
        val result = api.list(call, level)
        call.respond(result)
    }
}
