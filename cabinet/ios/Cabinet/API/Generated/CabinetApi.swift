// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

/// Клиентский API Cabinet: метод на операцию спеки, ошибки — значения `ApiError`.
protocol CabinetApi: Sendable {
    func absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void>

    func absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void>

    func accountDelete() async -> ApiResult<Void>

    func balance(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppBalanceResponse>

    func connect(body: ClientAppInvitationRequest) async -> ApiResult<Void>

    func home(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppHomeResponse>

    func invitations() async -> ApiResult<ClientAppInvitationsResponse>

    func login(body: ClientAppLoginRequest) async -> ApiResult<Void>

    func logout() async -> ApiResult<Void>

    func medicalCertificate(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMedicalCertificateResponse>

    func medicalCertificateUpload(orgId: OrgId, clientId: ClientId, file: UploadFile) async -> ApiResult<Void>

    func memberships(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMembershipsResponse>

    func mobileLogin(body: ClientAppLoginRequest) async -> ApiResult<ClientAppTokensResponse>

    func mobileRefresh(body: ClientAppRefreshRequest) async -> ApiResult<ClientAppTokensResponse>

    func notMe(body: ClientAppInvitationRequest) async -> ApiResult<Void>

    func privacyPolicy() async -> ApiResult<ClientAppDocumentResponse>

    func profiles() async -> ApiResult<ClientAppProfilesResponse>

    func refresh() async -> ApiResult<Void>

    func requestCall(body: ClientAppRequestCallRequest) async -> ApiResult<ClientAppRequestCallResponse>

    func requestCode(body: ClientAppRequestCodeRequest) async -> ApiResult<ClientAppRequestCodeResponse>

    func schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate?) async -> ApiResult<ClientAppScheduleResponse>

    func sessions() async -> ApiResult<ClientAppSessionsResponse>

    func sessionsTerminate(body: ClientAppTerminateSessionRequest) async -> ApiResult<Void>

    func sessionsTerminateOthers() async -> ApiResult<Void>

    func visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate?) async -> ApiResult<ClientAppVisitsResponse>
}

/// `CabinetApi` поверх транспорта: адрес, токен доступа и заголовки добавляет `ApiTransport`.
struct URLSessionCabinetApi: CabinetApi {
    let client: ApiClient

    func absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/absence-notices/cancel", body: .json(body))
    }

    func absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/absence-notices/create", body: .json(body))
    }

    func accountDelete() async -> ApiResult<Void> {
        await client.void(.post, "client-app/account/delete")
    }

    func balance(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppBalanceResponse> {
        await client.json(.get, "client-app/balance", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
        ])
    }

    func connect(body: ClientAppInvitationRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/connect", body: .json(body))
    }

    func home(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppHomeResponse> {
        await client.json(.get, "client-app/home", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
        ])
    }

    func invitations() async -> ApiResult<ClientAppInvitationsResponse> {
        await client.json(.get, "client-app/invitations")
    }

    func login(body: ClientAppLoginRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/auth/login", body: .json(body), authorized: false)
    }

    func logout() async -> ApiResult<Void> {
        await client.void(.post, "client-app/auth/logout")
    }

    func medicalCertificate(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMedicalCertificateResponse> {
        await client.json(.get, "client-app/medical-certificate", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
        ])
    }

    func medicalCertificateUpload(orgId: OrgId, clientId: ClientId, file: UploadFile) async -> ApiResult<Void> {
        var form = MultipartForm()
        form.append("orgId", orgId.value)
        form.append("clientId", clientId.value)
        form.append("file", file)
        return await client.void(.post, "client-app/medical-certificate/upload", body: .multipart(form))
    }

    func memberships(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMembershipsResponse> {
        await client.json(.get, "client-app/memberships", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
        ])
    }

    func mobileLogin(body: ClientAppLoginRequest) async -> ApiResult<ClientAppTokensResponse> {
        await client.json(.post, "client-app/auth/mobile/login", body: .json(body), authorized: false)
    }

    func mobileRefresh(body: ClientAppRefreshRequest) async -> ApiResult<ClientAppTokensResponse> {
        await client.json(.post, "client-app/auth/mobile/refresh", body: .json(body), authorized: false)
    }

    func notMe(body: ClientAppInvitationRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/not-me", body: .json(body))
    }

    func privacyPolicy() async -> ApiResult<ClientAppDocumentResponse> {
        await client.json(.get, "client-app/privacy-policy", authorized: false)
    }

    func profiles() async -> ApiResult<ClientAppProfilesResponse> {
        await client.json(.get, "client-app/profiles")
    }

    func refresh() async -> ApiResult<Void> {
        await client.void(.post, "client-app/auth/refresh", authorized: false)
    }

    func requestCall(body: ClientAppRequestCallRequest) async -> ApiResult<ClientAppRequestCallResponse> {
        await client.json(.post, "client-app/auth/request-call", body: .json(body), authorized: false)
    }

    func requestCode(body: ClientAppRequestCodeRequest) async -> ApiResult<ClientAppRequestCodeResponse> {
        await client.json(.post, "client-app/auth/request-code", body: .json(body), authorized: false)
    }

    func schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate?) async -> ApiResult<ClientAppScheduleResponse> {
        await client.json(.get, "client-app/schedule", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
            queryItem("weekOf", weekOf),
        ])
    }

    func sessions() async -> ApiResult<ClientAppSessionsResponse> {
        await client.json(.get, "client-app/sessions")
    }

    func sessionsTerminate(body: ClientAppTerminateSessionRequest) async -> ApiResult<Void> {
        await client.void(.post, "client-app/sessions/terminate", body: .json(body))
    }

    func sessionsTerminateOthers() async -> ApiResult<Void> {
        await client.void(.post, "client-app/sessions/terminate-others")
    }

    func visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate?) async -> ApiResult<ClientAppVisitsResponse> {
        await client.json(.get, "client-app/visits", query: [
            queryItem("orgId", orgId.value),
            queryItem("clientId", clientId.value),
            queryItem("monthOf", monthOf),
        ])
    }
}
