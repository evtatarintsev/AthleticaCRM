import io.ktor.server.routing.RoutingCall
import models.*

interface AdminApis {
    val admin: AdminApi
}

interface AdminApi {
    suspend fun reset(call: RoutingCall)
}
