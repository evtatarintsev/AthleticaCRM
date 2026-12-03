package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.customfields.CustomFieldDefinition

interface CustomFieldsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, entityType: String): List<CustomFieldDefinition>
    context(ctx: EmployeeRequestContext)
    suspend fun save(call: RoutingCall, body: SaveCustomFieldsRequest): List<CustomFieldDefinition>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.customFieldsRoutes(api: CustomFieldsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/custom-fields/list") {
            val authContext = employeeJwt(call)
            val entityType = param("entityType", call.request.queryParameters["entityType"], { it })
            val result = context(authContext) { api.list(call, entityType) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/custom-fields/save") {
            val authContext = employeeJwt(call)
            val body = call.receive<SaveCustomFieldsRequest>()
            val result = context(authContext) { api.save(call, body) }
            call.respond(result)
        }
    }
}
