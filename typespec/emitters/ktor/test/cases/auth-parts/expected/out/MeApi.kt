import com.example.ClientContext
import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import models.*

interface MeApi {
    context(ctx: ClientContext)
    suspend fun profile(call: RoutingCall): Profile
    suspend fun terms(call: RoutingCall): String
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.meRoutes(api: MeApi, clientJwt: suspend (RoutingCall) -> ClientContext) {
    authenticate("ClientJwt") {
        get("/api/me") {
            val authContext = clientJwt(call)
            val result = context(authContext) { api.profile(call) }
            call.respond(result)
        }
    }
    get("/api/terms") {
        val result = api.terms(call)
        call.respond(result)
    }
}
