import Foundation
import Testing

@testable import Cabinet

/// Модель «Устройства и вход» на подменном API: загрузка, завершение сеансов, удаление аккаунта и ошибки.
@MainActor
struct DevicesModelTests {
    let api = DevicesApi()
    /// Сколько раз удаление аккаунта убрало сеанс с устройства.
    let deleted = Counter()

    func model() -> DevicesModel {
        DevicesModel(api: api, onDeleted: { [deleted] in deleted.count += 1 })
    }

    @Test func loadsSessionsAndPhone() async {
        let model = model()
        await model.load()
        guard case .ready(let response) = model.state else {
            Issue.record("не загружено: \(model.state)")
            return
        }
        #expect(response.phone == "79991234567")
        #expect(response.sessions.filter(\.current).map(\.deviceName) == ["iOS"])
    }

    @Test func loadFailureShowsServerMessage() async {
        await api.respond(sessions: .failure(.business(status: 400, code: "X", message: "Нет доступа")))
        let model = model()
        await model.load()
        guard case .failed(let message) = model.state else {
            Issue.record("не ошибка: \(model.state)")
            return
        }
        #expect(message == "Нет доступа")
    }

    @Test func terminateOneSessionReloads() async {
        let model = model()
        await model.load()
        await model.terminate(ClientAppSessionId("s2"))
        #expect(await api.terminated == [ClientAppSessionId("s2")])
        #expect(await api.loads == 2)
        #expect(model.error == nil)
    }

    @Test func terminateOthersClosesConfirmAndReloads() async {
        let model = model()
        await model.load()
        model.confirm = .others
        await model.terminateOthers()
        #expect(await api.othersTerminated == 1)
        #expect(await api.loads == 2)
        #expect(model.confirm == nil)
    }

    @Test func actionFailureShowsErrorAndKeepsList() async {
        await api.respond(action: .failure(.unavailable))
        let model = model()
        await model.load()
        await model.terminate(ClientAppSessionId("s2"))
        #expect(model.error == tr("error.unavailable"))
        #expect(await api.loads == 1)
        guard case .ready = model.state else {
            Issue.record("список пропал: \(model.state)")
            return
        }
    }

    @Test func deleteAccountClearsSession() async {
        let model = model()
        model.confirm = .delete
        await model.deleteAccount()
        #expect(await api.accountsDeleted == 1)
        #expect(deleted.count == 1)
        #expect(model.confirm == nil)
    }

    @Test func failedDeleteKeepsSession() async {
        await api.respond(action: .failure(.business(status: 400, code: "X", message: "Ошибка")))
        let model = model()
        await model.deleteAccount()
        #expect(deleted.count == 0)
        #expect(model.error == "Ошибка")
    }

    @Test func deviceNameJoinsBrowserAndSystem() {
        func session(_ browser: String?, _ os: String?) -> ClientAppSessionSchema {
            DevicesApi.session("s", browser: browser, os: os, current: false)
        }
        #expect(session("Safari", "macOS").deviceName == "Safari · macOS")
        #expect(session(nil, "iOS").deviceName == "iOS")
        #expect(session(nil, nil).deviceName == nil)
    }
}

/// Счётчик вызовов из замыкания на главном акторе.
@MainActor
final class Counter {
    var count = 0
}

/// Подмена `CabinetApi` для «Устройств и входа»: сеансы и действия отвечают настроенными ответами и считаются,
/// прочие операции отвечают `unavailable`.
actor DevicesApi: CabinetApi {
    private var sessionsResult: ApiResult<ClientAppSessionsResponse> = .success(
        ClientAppSessionsResponse(
            sessions: [
                session("s1", browser: nil, os: "iOS", current: true),
                session("s2", browser: "Safari", os: "macOS", current: false),
            ],
            phone: "79991234567"))
    private var actionResult: ApiResult<Void> = .success(())
    /// Загрузки сеансов.
    private(set) var loads = 0
    /// Завершённые по одному сеансы.
    private(set) var terminated: [ClientAppSessionId] = []
    /// Завершения всех других сеансов.
    private(set) var othersTerminated = 0
    /// Удаления аккаунта.
    private(set) var accountsDeleted = 0

    /// Сеанс [id] с браузером [browser], системой [os] и признаком текущего [current].
    static func session(_ id: String, browser: String?, os: String?, current: Bool) -> ClientAppSessionSchema {
        ClientAppSessionSchema(
            id: ClientAppSessionId(id), browser: browser, os: os, platform: .ios, ip: nil, createdAt: .now,
            lastSeenAt: .now, current: current)
    }

    /// Задаёт ответы: [sessions] — на список, [action] — на завершение и удаление.
    func respond(sessions: ApiResult<ClientAppSessionsResponse>? = nil, action: ApiResult<Void>? = nil) {
        sessionsResult = sessions ?? sessionsResult
        actionResult = action ?? actionResult
    }

    func sessions() async -> ApiResult<ClientAppSessionsResponse> {
        loads += 1
        return sessionsResult
    }

    func sessionsTerminate(body: ClientAppTerminateSessionRequest) async -> ApiResult<Void> {
        terminated.append(body.sessionId)
        return actionResult
    }

    func sessionsTerminateOthers() async -> ApiResult<Void> {
        othersTerminated += 1
        return actionResult
    }

    func accountDelete() async -> ApiResult<Void> {
        accountsDeleted += 1
        return actionResult
    }

    func absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> { .failure(.unavailable) }
    func absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest) async -> ApiResult<Void> { .failure(.unavailable) }
    func balance(orgId: OrgId, clientId: ClientId) async -> ApiResult<ClientAppBalanceResponse> {
        .failure(.unavailable)
    }
    func connect(body: ClientAppInvitationRequest) async -> ApiResult<Void> { .failure(.unavailable) }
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
    func mobileLogin(body: ClientAppLoginRequest) async -> ApiResult<ClientAppTokensResponse> { .failure(.unavailable) }
    func mobileRefresh(body: ClientAppRefreshRequest) async -> ApiResult<ClientAppTokensResponse> {
        .failure(.unavailable)
    }
    func notMe(body: ClientAppInvitationRequest) async -> ApiResult<Void> { .failure(.unavailable) }
    func privacyPolicy() async -> ApiResult<ClientAppDocumentResponse> { .failure(.unavailable) }
    func profiles() async -> ApiResult<ClientAppProfilesResponse> { .failure(.unavailable) }
    func refresh() async -> ApiResult<Void> { .failure(.unavailable) }
    func requestCall(body: ClientAppRequestCallRequest) async -> ApiResult<ClientAppRequestCallResponse> {
        .failure(.unavailable)
    }
    func requestCode(body: ClientAppRequestCodeRequest) async -> ApiResult<ClientAppRequestCodeResponse> {
        .failure(.unavailable)
    }
    func schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate?) async -> ApiResult<ClientAppScheduleResponse> {
        .failure(.unavailable)
    }
    func visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate?) async -> ApiResult<ClientAppVisitsResponse> {
        .failure(.unavailable)
    }
}
