package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.SessionId

interface AttendanceApi {
    context(ctx: EmployeeRequestContext)
    suspend fun client(call: RoutingCall, clientId: ClientId, from: LocalDate, to: LocalDate): ClientAttendanceResponse
    context(ctx: EmployeeRequestContext)
    suspend fun group(call: RoutingCall, groupId: GroupId, from: LocalDate, to: LocalDate): GroupAttendanceResponse
    context(ctx: EmployeeRequestContext)
    suspend fun complete(call: RoutingCall, body: CompleteSessionRequest): SessionJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun debitPreview(call: RoutingCall, sessionId: SessionId): SessionDebitPreviewResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journal(call: RoutingCall, sessionId: SessionId): SessionJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journalAddParticipant(call: RoutingCall, body: JournalParticipantRequest): SessionJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journalMark(call: RoutingCall, body: MarkAttendanceRequest): SessionJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journalMarkRemainingAbsent(call: RoutingCall, body: MarkRemainingAbsentRequest): SessionJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journalRemoveParticipant(call: RoutingCall, body: JournalParticipantRequest): SessionJournalResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.attendanceRoutes(api: AttendanceApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/attendance/client") {
            val clientId = param("clientId", call.request.queryParameters["clientId"], { decodeJson<ClientId>(it) })
            val from = param("from", call.request.queryParameters["from"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val to = param("to", call.request.queryParameters["to"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(employeeJwt(call)) { api.client(call, clientId, from, to) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/attendance/group") {
            val groupId = param("groupId", call.request.queryParameters["groupId"], { decodeJson<GroupId>(it) })
            val from = param("from", call.request.queryParameters["from"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val to = param("to", call.request.queryParameters["to"], { runCatching { LocalDate.parse(it) }.getOrNull() })
            val result = context(employeeJwt(call)) { api.group(call, groupId, from, to) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/complete") {
            val body = call.receive<CompleteSessionRequest>()
            val result = context(employeeJwt(call)) { api.complete(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/sessions/debit-preview") {
            val sessionId = param("sessionId", call.request.queryParameters["sessionId"], { decodeJson<SessionId>(it) })
            val result = context(employeeJwt(call)) { api.debitPreview(call, sessionId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/sessions/journal") {
            val sessionId = param("sessionId", call.request.queryParameters["sessionId"], { decodeJson<SessionId>(it) })
            val result = context(employeeJwt(call)) { api.journal(call, sessionId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/journal/add-participant") {
            val body = call.receive<JournalParticipantRequest>()
            val result = context(employeeJwt(call)) { api.journalAddParticipant(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/journal/mark") {
            val body = call.receive<MarkAttendanceRequest>()
            val result = context(employeeJwt(call)) { api.journalMark(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/journal/mark-remaining-absent") {
            val body = call.receive<MarkRemainingAbsentRequest>()
            val result = context(employeeJwt(call)) { api.journalMarkRemainingAbsent(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/journal/remove-participant") {
            val body = call.receive<JournalParticipantRequest>()
            val result = context(employeeJwt(call)) { api.journalRemoveParticipant(call, body) }
            call.respond(result)
        }
    }
}
