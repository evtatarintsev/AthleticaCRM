package org.athletica.crm.api.generated

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

interface CabinetApis {
    val clientApp: ClientAppApi
    val clientAppAuth: ClientAppAuthApi
}

interface ClientAppApi {
    suspend fun absenceNoticesCancel(call: RoutingCall, body: ClientAppAbsenceNoticeRequest)
    suspend fun absenceNoticesCreate(call: RoutingCall, body: ClientAppAbsenceNoticeRequest)
    suspend fun balance(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppBalanceResponse
    suspend fun connect(call: RoutingCall, body: ClientAppInvitationRequest)
    suspend fun home(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppHomeResponse
    suspend fun invitations(call: RoutingCall): ClientAppInvitationsResponse
    suspend fun medicalCertificate(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppMedicalCertificateResponse
    suspend fun medicalCertificateUpload(call: RoutingCall)
    suspend fun memberships(call: RoutingCall, orgId: OrgId, clientId: ClientId): ClientAppMembershipsResponse
    suspend fun notMe(call: RoutingCall, body: ClientAppInvitationRequest)
    suspend fun privacyPolicy(call: RoutingCall): ClientAppDocumentResponse
    suspend fun profiles(call: RoutingCall): ClientAppProfilesResponse
    suspend fun schedule(call: RoutingCall, orgId: OrgId, clientId: ClientId, weekOf: LocalDate?): ClientAppScheduleResponse
    suspend fun visits(call: RoutingCall, orgId: OrgId, clientId: ClientId, monthOf: LocalDate?): ClientAppVisitsResponse
}

interface ClientAppAuthApi {
    suspend fun accountDelete(call: RoutingCall)
    suspend fun login(call: RoutingCall, body: ClientAppLoginRequest)
    suspend fun logout(call: RoutingCall)
    suspend fun mobileLogin(call: RoutingCall, body: ClientAppLoginRequest): ClientAppTokensResponse
    suspend fun mobileRefresh(call: RoutingCall, body: ClientAppRefreshRequest): ClientAppTokensResponse
    suspend fun refresh(call: RoutingCall)
    suspend fun requestCall(call: RoutingCall, body: ClientAppRequestCallRequest): ClientAppRequestCallResponse
    suspend fun requestCode(call: RoutingCall, body: ClientAppRequestCodeRequest): ClientAppRequestCodeResponse
    suspend fun sessions(call: RoutingCall): ClientAppSessionsResponse
    suspend fun sessionsTerminate(call: RoutingCall, body: ClientAppTerminateSessionRequest)
    suspend fun sessionsTerminateOthers(call: RoutingCall)
}
