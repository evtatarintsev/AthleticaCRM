import io.ktor.server.routing.RoutingCall
import models.*

interface CabinetApis {
    val me: MeApi
}

interface MeApi {
    suspend fun profile(call: RoutingCall): Profile
    suspend fun terms(call: RoutingCall): String
}
