import com.example.Level
import com.example.ids.ClientId
import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface DemoApi {
    suspend fun draw(call: RoutingCall, drawing: Drawing)
    suspend fun getClient(call: RoutingCall, id: ClientId, level: Level?, manager: ClientId?): Client
    suspend fun setChannel(call: RoutingCall, channel: Channel)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(api: DemoApi) {
    post("/drawings") {
        val drawing = call.receive<Drawing>()
        api.draw(call, drawing)
        call.respond(HttpStatusCode.NoContent)
    }
    get("/clients/{id}") {
        val id = param("id", call.pathParameters["id"], { decodeJson<ClientId>(it) })
        val level = optParam("level", call.request.queryParameters["level"], { decodeJson<Level>(it) })
        val manager = optParam("x-manager", call.request.headers["x-manager"], { decodeJson<ClientId>(it) })
        val result = api.getClient(call, id, level, manager)
        call.respond(result)
    }
    post("/channels") {
        val channel = call.receive<Channel>()
        api.setChannel(call, channel)
        call.respond(HttpStatusCode.NoContent)
    }
}
