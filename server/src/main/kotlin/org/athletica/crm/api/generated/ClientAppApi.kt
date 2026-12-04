package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.ClientAccountContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

interface ClientAppApi {
    context(ctx: ClientAccountContext)
    suspend fun absenceNoticesCancel(call: RoutingCall, body: ClientAppAbsenceNoticeRequest)
    context(ctx: ClientAccountContext)
    suspend fun absenceNoticesCreate(call: RoutingCall, body: ClientAppAbsenceNoticeRequest)
    context(ctx: ClientAccountContext)
    suspend fun balance(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppBalanceResponse
    context(ctx: ClientAccountContext)
    suspend fun connect(call: RoutingCall, body: ClientAppInvitationRequest)
    context(ctx: ClientAccountContext)
    suspend fun home(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppHomeResponse
    context(ctx: ClientAccountContext)
    suspend fun invitations(call: RoutingCall): ClientAppInvitationsResponse
    context(ctx: ClientAccountContext)
    suspend fun medicalCertificate(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppMedicalCertificateResponse
    context(ctx: ClientAccountContext)
    suspend fun medicalCertificateUpload(call: RoutingCall)
    context(ctx: ClientAccountContext)
    suspend fun memberships(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppMembershipsResponse
    context(ctx: ClientAccountContext)
    suspend fun notMe(call: RoutingCall, body: ClientAppInvitationRequest)
    suspend fun privacyPolicy(call: RoutingCall): ClientAppDocumentResponse
    context(ctx: ClientAccountContext)
    suspend fun profiles(call: RoutingCall): ClientAppProfilesResponse
    context(ctx: ClientAccountContext)
    suspend fun schedule(call: RoutingCall, orgId: OrgId, clientId: ClientId, weekOf: LocalDate?): ClientAppScheduleResponse
    context(ctx: ClientAccountContext)
    suspend fun visits(call: RoutingCall, orgId: OrgId, clientId: ClientId, monthOf: LocalDate?): ClientAppVisitsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.clientAppRoutes(api: ClientAppApi, clientJwt: suspend (RoutingCall) -> ClientAccountContext) {
    authenticate("ClientJwt") {
        post("/api/client-app/absence-notices/cancel") {
            val authContext = clientJwt(call)
            val body = call.receive<ClientAppAbsenceNoticeRequest>()
            context(authContext) { api.absenceNoticesCancel(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/absence-notices/create") {
            val authContext = clientJwt(call)
            val body = call.receive<ClientAppAbsenceNoticeRequest>()
            context(authContext) { api.absenceNoticesCreate(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/balance") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.balance(call, orgId, clientId) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/connect") {
            val authContext = clientJwt(call)
            val body = call.receive<ClientAppInvitationRequest>()
            context(authContext) { api.connect(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/home") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.home(call, orgId, clientId) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/invitations") {
            val authContext = clientJwt(call)
            val result = context(authContext) { api.invitations(call) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/medical-certificate") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.medicalCertificate(call, orgId, clientId) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/medical-certificate/upload") {
            val authContext = clientJwt(call)
            context(authContext) { api.medicalCertificateUpload(call) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/memberships") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = context(authContext) { api.memberships(call, orgId, clientId) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/not-me") {
            val authContext = clientJwt(call)
            val body = call.receive<ClientAppInvitationRequest>()
            context(authContext) { api.notMe(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    get("/api/client-app/privacy-policy") {
        val result = api.privacyPolicy(call)
        call.respond(result)
    }
    authenticate("ClientJwt") {
        get("/api/client-app/profiles") {
            val authContext = clientJwt(call)
            val result = context(authContext) { api.profiles(call) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/schedule") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val weekOf = optParam("weekOf", call.request.queryParameters["weekOf"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(authContext) { api.schedule(call, orgId, clientId, weekOf) }
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/visits") {
            val authContext = clientJwt(call)
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val monthOf = optParam("monthOf", call.request.queryParameters["monthOf"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(authContext) { api.visits(call, orgId, clientId, monthOf) }
            call.respond(result)
        }
    }
}
