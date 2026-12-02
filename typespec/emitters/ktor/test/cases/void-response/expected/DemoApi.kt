import io.ktor.server.routing.RoutingCall

interface DemoApis {
    val demo: DemoApi
}

interface DemoApi {
    suspend fun logout(call: RoutingCall)
    suspend fun startJob(call: RoutingCall)
}
