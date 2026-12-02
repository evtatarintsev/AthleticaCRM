import com.example.Level
import com.example.ids.ClientId
import io.ktor.server.routing.RoutingCall
import models.*

interface DemoApis {
    val demo: DemoApi
}

interface DemoApi {
    suspend fun draw(call: RoutingCall, drawing: Drawing)
    suspend fun getClient(call: RoutingCall, id: ClientId, level: Level?, manager: ClientId?): Client
    suspend fun setChannel(call: RoutingCall, channel: Channel)
}
