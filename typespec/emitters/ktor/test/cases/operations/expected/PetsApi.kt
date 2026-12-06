import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface PetsApi {
    suspend fun list(call: RoutingCall, limit: Int?): List<Pet>
    suspend fun read(call: RoutingCall, id: Long, traceId: String): Pet
    suspend fun create(call: RoutingCall, pet: Pet): Pet
    suspend fun delete(call: RoutingCall, id: Long)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.petsRoutes(api: PetsApi) {
    get("/pets") {
        val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull)
        val result = api.list(call, limit)
        call.respond(result)
    }
    get("/pets/{id}") {
        val id = param("id", call.pathParameters["id"], String::toLongOrNull)
        val traceId = param("x-trace-id", call.request.headers["x-trace-id"], { it })
        val result = api.read(call, id, traceId)
        call.respond(result)
    }
    post("/pets") {
        val pet = call.receive<Pet>()
        val result = api.create(call, pet)
        call.respond(result)
    }
    delete("/pets/{id}") {
        val id = param("id", call.pathParameters["id"], String::toLongOrNull)
        api.delete(call, id)
        call.respond(HttpStatusCode.NoContent)
    }
}
