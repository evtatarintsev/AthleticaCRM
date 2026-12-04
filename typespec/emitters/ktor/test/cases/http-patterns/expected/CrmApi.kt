import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import models.*

interface CrmApi {
    suspend fun events(call: RoutingCall, filter: Filter?, since: LocalDate?): List<Event>
    suspend fun addEvent(call: RoutingCall, body: Event): Event
    suspend fun change(call: RoutingCall, body: Change)
    suspend fun export(call: RoutingCall): ByteArray
    suspend fun report(call: RoutingCall): ByteArray
    suspend fun upload(call: RoutingCall): Event
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.crmRoutes(api: CrmApi) {
    get("/api/events") {
        val filter = optParam("filter", call.request.queryParameters["filter"], { decodeJson<Filter>(it) })
        val since = optParam("since", call.request.queryParameters["since"], { runCatching { LocalDate.parse(it) }.getOrNull() })
        val result = api.events(call, filter, since)
        call.respond(result)
    }
    post("/api/events") {
        val body = call.receive<Event>()
        val result = api.addEvent(call, body)
        call.respond(HttpStatusCode.Created, result)
    }
    post("/api/change") {
        val body = call.receive<Change>()
        api.change(call, body)
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/export") {
        val result = api.export(call)
        call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
    }
    post("/api/report") {
        val result = api.report(call)
        call.respondBytes(result, status = HttpStatusCode.OK)
    }
    post("/api/upload") {
        val result = api.upload(call)
        call.respond(result)
    }
}
