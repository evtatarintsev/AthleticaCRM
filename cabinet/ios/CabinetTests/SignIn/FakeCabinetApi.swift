import Foundation

@testable import Cabinet

/// Подмена `CabinetApi` для тестов: операции входа и профилей отвечают настроенными ответами и запоминают запросы,
/// прочие операции отвечают `unavailable`.
actor FakeCabinetApi: CabinetApi {
    /// Ответ на запрос звонка.
    var call: ApiResult<ClientAppRequestCallResponse> = .success(
        ClientAppRequestCallResponse(
            started: true, retryAfterSeconds: 60, callPhone: "78005008275", expiresInSeconds: 300, termsVersion: "v1",
            callSecret: "secret-1"))
    /// Ответ на запрос кода.
    var code: ApiResult<ClientAppRequestCodeResponse> = .success(
        ClientAppRequestCodeResponse(sent: true, retryAfterSeconds: 60, termsVersion: "v1"))
    /// Ответ на вход.
    var login: ApiResult<ClientAppTokensResponse> = .failure(
        .business(status: 400, code: "CLIENT_APP_CALL_PENDING", message: "Ждём звонка"))
    /// Запросы входа.
    private(set) var logins: [ClientAppLoginRequest] = []
    /// Действие, пока запрос входа в пути: до его ответа.
    private var duringLogin: (@Sendable () async -> Void)?
    /// Ответ на профили.
    var profilesResult: ApiResult<ClientAppProfilesResponse> = .failure(.unavailable)
    /// Ответ на «Подключить» и «Это не я».
    var answerResult: ApiResult<Void> = .success(())
    /// Ответы на приглашения: действие и организация.
    private(set) var answers: [(String, OrgId)] = []

    /// Задаёт ответы: [profiles] — на профили, [answer] — на ответ на приглашение.
    func respond(profiles: ApiResult<ClientAppProfilesResponse>? = nil, answer: ApiResult<Void>? = nil) {
        profilesResult = profiles ?? profilesResult
        answerResult = answer ?? answerResult
    }

    /// Задаёт ответы: [call] — на звонок, [code] — на код, [login] — на вход.
    func respond(
        call: ApiResult<ClientAppRequestCallResponse>? = nil,
        code: ApiResult<ClientAppRequestCodeResponse>? = nil,
        login: ApiResult<ClientAppTokensResponse>? = nil
    ) {
        self.call = call ?? self.call
        self.code = code ?? self.code
        self.login = login ?? self.login
    }

    func requestCall(body: ClientAppRequestCallRequest) async -> ApiResult<ClientAppRequestCallResponse> { call }

    func requestCode(body: ClientAppRequestCodeRequest) async -> ApiResult<ClientAppRequestCodeResponse> { code }

    /// Выполняет [action], пока запрос входа в пути.
    func whileLoggingIn(_ action: @escaping @Sendable () async -> Void) {
        duringLogin = action
    }

    func mobileLogin(body: ClientAppLoginRequest) async -> ApiResult<ClientAppTokensResponse> {
        logins.append(body)
        await duringLogin?()
        return login
    }

    func absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> { .failure(.unavailable) }

    func absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> { .failure(.unavailable) }

    func accountDelete() async -> ApiResult<Void> { .failure(.unavailable) }

    func balance(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppBalanceResponse> {
        .failure(.unavailable)
    }

    func connect(body: ClientAppInvitationRequest) async -> ApiResult<Void> {
        answers.append(("connect", body.orgId))
        return answerResult
    }

    func home(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppHomeResponse> { .failure(.unavailable) }

    func invitations() async -> ApiResult<ClientAppInvitationsResponse> { .failure(.unavailable) }

    func login(body: ClientAppLoginRequest) async -> ApiResult<Void> { .failure(.unavailable) }

    func logout() async -> ApiResult<Void> { .failure(.unavailable) }

    func medicalCertificate(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMedicalCertificateResponse> {
        .failure(.unavailable)
    }

    func medicalCertificateUpload(orgId: OrgId, clientId: ClientId, file: UploadFile) async -> ApiResult<Void> {
        .failure(.unavailable)
    }

    func memberships(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppMembershipsResponse> {
        .failure(.unavailable)
    }

    func mobileRefresh(body: ClientAppRefreshRequest) async -> ApiResult<ClientAppTokensResponse> {
        .failure(.unavailable)
    }

    func notMe(body: ClientAppInvitationRequest) async -> ApiResult<Void> {
        answers.append(("notMe", body.orgId))
        return answerResult
    }

    func privacyPolicy() async -> ApiResult<ClientAppDocumentResponse> { .failure(.unavailable) }

    func profiles() async -> ApiResult<ClientAppProfilesResponse> { profilesResult }

    func refresh() async -> ApiResult<Void> { .failure(.unavailable) }

    func schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate?) async -> ApiResult<ClientAppScheduleResponse> {
        .failure(.unavailable)
    }

    func sessions() async -> ApiResult<ClientAppSessionsResponse> { .failure(.unavailable) }

    func sessionsTerminate(body: ClientAppTerminateSessionRequest) async -> ApiResult<Void> { .failure(.unavailable) }

    func sessionsTerminateOthers() async -> ApiResult<Void> { .failure(.unavailable) }

    func visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate?) async -> ApiResult<ClientAppVisitsResponse> {
        .failure(.unavailable)
    }
}
