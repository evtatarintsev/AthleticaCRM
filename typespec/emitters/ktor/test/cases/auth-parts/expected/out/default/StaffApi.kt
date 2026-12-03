import io.ktor.server.routing.RoutingCall
import models.*

interface StaffApis {
    val staff: StaffApi
}

interface StaffApi {
    suspend fun ping(call: RoutingCall)
}
