package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface TariffsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun archive(call: RoutingCall, body: ArchiveTariffPlanRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateTariffPlanRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: TariffPlanListRequest): TariffPlanListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateTariffPlanRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.tariffsRoutes(api: TariffsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/tariffs/archive") {
            val authContext = employeeJwt(call)
            val body = call.receive<ArchiveTariffPlanRequest>()
            context(authContext) { api.archive(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tariffs/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateTariffPlanRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tariffs/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<TariffPlanListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/tariffs/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateTariffPlanRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
