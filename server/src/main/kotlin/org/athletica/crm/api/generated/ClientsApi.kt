package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId

interface ClientsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun addToGroup(call: RoutingCall, body: AddClientsToGroupRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun addToGroups(call: RoutingCall, body: AddClientToGroupsRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun archive(call: RoutingCall, body: ArchiveClientRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateClientRequest): ClientDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, id: ClientId): ClientDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun docsAttach(call: RoutingCall, body: AttachClientDocRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun docsDelete(call: RoutingCall, body: DeleteClientDocRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun docsRename(call: RoutingCall, body: RenameClientDocRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun edit(call: RoutingCall, body: EditClientRequest): ClientDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun export(call: RoutingCall, body: ClientExportRequest): ByteArray
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: ClientListRequest): ClientListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificateClear(call: RoutingCall, body: MedicalCertificateClientRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificateConfirm(call: RoutingCall, body: ConfirmMedicalCertificateRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificateReject(call: RoutingCall, body: MedicalCertificateClientRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun medicalCertificateSet(call: RoutingCall, body: SetMedicalCertificateRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun removeFromGroup(call: RoutingCall, body: RemoveClientFromGroupRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun restore(call: RoutingCall, body: RestoreClientRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun unpaidSessions(call: RoutingCall, body: ClientUnpaidSessionsRequest): UnpaidSessionsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientsRoutes(api: ClientsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/clients/add-to-group") {
            val authContext = employeeJwt(call)
            val body = call.receive<AddClientsToGroupRequest>()
            context(authContext) { api.addToGroup(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/add-to-groups") {
            val authContext = employeeJwt(call)
            val body = call.receive<AddClientToGroupsRequest>()
            context(authContext) { api.addToGroups(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/archive") {
            val authContext = employeeJwt(call)
            val body = call.receive<ArchiveClientRequest>()
            context(authContext) { api.archive(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateClientRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/clients/detail") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/docs/attach") {
            val authContext = employeeJwt(call)
            val body = call.receive<AttachClientDocRequest>()
            context(authContext) { api.docsAttach(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/docs/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteClientDocRequest>()
            context(authContext) { api.docsDelete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/docs/rename") {
            val authContext = employeeJwt(call)
            val body = call.receive<RenameClientDocRequest>()
            context(authContext) { api.docsRename(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/edit") {
            val authContext = employeeJwt(call)
            val body = call.receive<EditClientRequest>()
            val result = context(authContext) { api.edit(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/export") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientExportRequest>()
            val result = context(authContext) { api.export(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/medical-certificate/clear") {
            val authContext = employeeJwt(call)
            val body = call.receive<MedicalCertificateClientRequest>()
            context(authContext) { api.medicalCertificateClear(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/medical-certificate/confirm") {
            val authContext = employeeJwt(call)
            val body = call.receive<ConfirmMedicalCertificateRequest>()
            context(authContext) { api.medicalCertificateConfirm(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/medical-certificate/reject") {
            val authContext = employeeJwt(call)
            val body = call.receive<MedicalCertificateClientRequest>()
            context(authContext) { api.medicalCertificateReject(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/medical-certificate/set") {
            val authContext = employeeJwt(call)
            val body = call.receive<SetMedicalCertificateRequest>()
            context(authContext) { api.medicalCertificateSet(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/remove-from-group") {
            val authContext = employeeJwt(call)
            val body = call.receive<RemoveClientFromGroupRequest>()
            context(authContext) { api.removeFromGroup(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/restore") {
            val authContext = employeeJwt(call)
            val body = call.receive<RestoreClientRequest>()
            context(authContext) { api.restore(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/clients/unpaid-sessions") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientUnpaidSessionsRequest>()
            val result = context(authContext) { api.unpaidSessions(call, body) }
            call.respond(result)
        }
    }
}
