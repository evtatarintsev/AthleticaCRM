import io.ktor.server.routing.RoutingCall
import models.*

interface DemoApis {
    val pets: PetsApi
    val smth: SmthApi
}

interface PetsApi {
    suspend fun list(call: RoutingCall, limit: Int?): List<Pet>
    suspend fun read(call: RoutingCall, id: Long, traceId: String): Pet
    suspend fun create(call: RoutingCall, pet: Pet): Pet
    suspend fun delete(call: RoutingCall, id: Long)
}

interface SmthApi {
    suspend fun list(call: RoutingCall, limit: Int?): List<Good>
}
