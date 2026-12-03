package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.plugins.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.cabinetRoutes(apis: CabinetApis) {
    authenticate("ClientJwt") {
        post("/api/client-app/absence-notices/cancel") {
            val body = call.receive<ClientAppAbsenceNoticeRequest>()
            apis.clientApp.absenceNoticesCancel(call, body)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/absence-notices/create") {
            val body = call.receive<ClientAppAbsenceNoticeRequest>()
            apis.clientApp.absenceNoticesCreate(call, body)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/balance") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = apis.clientApp.balance(call, orgId, clientId)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/connect") {
            val body = call.receive<ClientAppInvitationRequest>()
            apis.clientApp.connect(call, body)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/home") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = apis.clientApp.home(call, orgId, clientId)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/invitations") {
            val result = apis.clientApp.invitations(call)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/medical-certificate") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = apis.clientApp.medicalCertificate(call, orgId, clientId)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/medical-certificate/upload") {
            apis.clientApp.medicalCertificateUpload(call)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/memberships") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val result = apis.clientApp.memberships(call, orgId, clientId)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/not-me") {
            val body = call.receive<ClientAppInvitationRequest>()
            apis.clientApp.notMe(call, body)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    get("/api/client-app/privacy-policy") {
        val result = apis.clientApp.privacyPolicy(call)
        call.respond(result)
    }
    authenticate("ClientJwt") {
        get("/api/client-app/profiles") {
            val result = apis.clientApp.profiles(call)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/schedule") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val weekOf = optParam("weekOf", call.request.queryParameters["weekOf"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = apis.clientApp.schedule(call, orgId, clientId, weekOf)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        get("/api/client-app/visits") {
            val orgId = param("orgId", call.request.queryParameters["orgId"], { decodeJson<OrgId>(it) })
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val monthOf = optParam("monthOf", call.request.queryParameters["monthOf"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = apis.clientApp.visits(call, orgId, clientId, monthOf)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/account/delete") {
            apis.clientAppAuth.accountDelete(call)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    post("/api/client-app/auth/login") {
        val body = call.receive<ClientAppLoginRequest>()
        apis.clientAppAuth.login(call, body)
        call.respond(HttpStatusCode.OK, Unit)
    }
    authenticate("ClientJwt") {
        post("/api/client-app/auth/logout") {
            apis.clientAppAuth.logout(call)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    post("/api/client-app/auth/mobile/login") {
        val body = call.receive<ClientAppLoginRequest>()
        val result = apis.clientAppAuth.mobileLogin(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/mobile/refresh") {
        val body = call.receive<ClientAppRefreshRequest>()
        val result = apis.clientAppAuth.mobileRefresh(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/refresh") {
        apis.clientAppAuth.refresh(call)
        call.respond(HttpStatusCode.OK, Unit)
    }
    post("/api/client-app/auth/request-call") {
        val body = call.receive<ClientAppRequestCallRequest>()
        val result = apis.clientAppAuth.requestCall(call, body)
        call.respond(result)
    }
    post("/api/client-app/auth/request-code") {
        val body = call.receive<ClientAppRequestCodeRequest>()
        val result = apis.clientAppAuth.requestCode(call, body)
        call.respond(result)
    }
    authenticate("ClientJwt") {
        get("/api/client-app/sessions") {
            val result = apis.clientAppAuth.sessions(call)
            call.respond(result)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/sessions/terminate") {
            val body = call.receive<ClientAppTerminateSessionRequest>()
            apis.clientAppAuth.sessionsTerminate(call, body)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("ClientJwt") {
        post("/api/client-app/sessions/terminate-others") {
            apis.clientAppAuth.sessionsTerminateOthers(call)
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}

private fun <T : Any> param(name: String, raw: String?, parse: (String) -> T?): T =
    optParam(name, raw ?: throw BadRequestException("Missing parameter $name"), parse)!!

private fun <T : Any> optParam(name: String, raw: String?, parse: (String) -> T?): T? =
    raw?.let { parse(it) ?: throw BadRequestException("Invalid parameter $name") }

// enum and @kotlinType query/path/header values go through the type's serializer, as in JSON
private inline fun <reified T> decodeJson(raw: String): T? =
    runCatching { Json.decodeFromJsonElement<T>(JsonPrimitive(raw)) }.getOrNull()
