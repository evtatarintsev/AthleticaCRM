import io.ktor.server.routing.RoutingCall
import models.*

interface DemoApis {
    val clients: ClientsApi
}

/** Client operations. */
interface ClientsApi {
    /** Lists active clients. */
    suspend fun list(call: RoutingCall, level: Level?): List<Client>
}
