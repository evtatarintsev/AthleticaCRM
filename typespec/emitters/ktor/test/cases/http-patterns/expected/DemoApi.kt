import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import models.*

interface DemoApis {
    val crm: CrmApi
}

interface CrmApi {
    suspend fun events(call: RoutingCall, filter: Filter?, since: LocalDate?): List<Event>
    suspend fun addEvent(call: RoutingCall, body: Event): Event
    suspend fun change(call: RoutingCall, body: Change)
    suspend fun export(call: RoutingCall): ByteArray
    suspend fun upload(call: RoutingCall): Event
}
