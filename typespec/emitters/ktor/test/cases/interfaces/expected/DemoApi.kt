import io.ktor.server.routing.RoutingCall
import models.*

interface DemoApis {
    val demo: DemoApi
    val admin: AdminApi
    val clientNotes: ClientNotesApi
    val groups: GroupsApi
}

interface DemoApi {
    suspend fun health(call: RoutingCall): String
}

interface AdminApi {
    suspend fun reset(call: RoutingCall)
}

interface ClientNotesApi {
    suspend fun list(call: RoutingCall): List<Note>
}

interface GroupsApi {
    suspend fun list(call: RoutingCall): List<String>
}
