import Foundation

/// Транспорт поверх [session] без заголовков и авторизации.
struct URLSessionTransport: ApiTransport {
    let session: URLSession

    func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse) {
        let (data, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse else {
            throw URLError(.badServerResponse)
        }
        return (data, http)
    }
}

/// Транспорт кабинета поверх [base]: `User-Agent` (по нему сервер подписывает сеанс системой «iOS»),
/// язык интерфейса в `Accept-Language` и токены сеанса из [sessions] в `Authorization: Bearer`.
/// На 401 сеанс продлевается одним `mobileRefresh` на все параллельные запросы, и запрос повторяется
/// один раз. `WWW-Authenticate` не нужен: на отозванный сеанс сервер отвечает 401 без него. Отказ
/// сервера в продлении (401 или бизнес-ошибка, кроме 429) удаляет сеанс и публикует [signedOut];
/// сбой сети и 429 сеанс не трогают.
actor AuthorizedTransport: ApiTransport {
    private let base: any ApiTransport
    private let baseURL: URL
    private let sessions: any SessionStore
    private let userAgent: String
    private let language: String
    /// Токены сеанса; `nil` — не вошли.
    private var tokens: Tokens?
    /// Идущее продление сеанса, которого ждут все запросы с 401.
    private var refreshing: Task<Tokens?, Never>?
    private let signedOutContinuation: AsyncStream<Void>.Continuation

    /// Событие «сеанс удалён после отказа в продлении»: приложение показывает вход.
    nonisolated let signedOut: AsyncStream<Void>

    /// Транспорт над [base] с базовым адресом API [baseURL] (для `mobileRefresh`), сеансом [sessions],
    /// заголовками `User-Agent` [userAgent] и `Accept-Language` [language].
    init(base: any ApiTransport, baseURL: URL, sessions: any SessionStore, userAgent: String, language: String) {
        self.base = base
        self.baseURL = baseURL
        self.sessions = sessions
        self.userAgent = userAgent
        self.language = language
        self.tokens = sessions.load()
        (signedOut, signedOutContinuation) = AsyncStream.makeStream(of: Void.self)
    }

    /// Есть ли сеанс на устройстве.
    var isSignedIn: Bool { tokens != nil }

    /// Открывает сеанс с токенами [tokens] после входа.
    func signIn(_ tokens: Tokens) {
        sessions.save(tokens)
        self.tokens = tokens
    }

    /// Удаляет сеанс с устройства: выход или удаление аккаунта.
    func signOut() {
        sessions.clear()
        tokens = nil
    }

    func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse) {
        var request = request
        request.setValue(userAgent, forHTTPHeaderField: "User-Agent")
        request.setValue(language, forHTTPHeaderField: "Accept-Language")
        guard authorized, let used = tokens else {
            return try await base.send(request, authorized: authorized)
        }
        let response = try await base.send(bearer(request, used), authorized: true)
        guard response.1.statusCode == 401, let fresh = await refreshed(after: used) else {
            return response
        }
        return try await base.send(bearer(request, fresh), authorized: true)
    }

    /// Запрос [request] с токеном доступа из [tokens].
    private func bearer(_ request: URLRequest, _ tokens: Tokens) -> URLRequest {
        var request = request
        request.setValue("Bearer \(tokens.accessToken)", forHTTPHeaderField: "Authorization")
        return request
    }

    /// Токены после 401 на токенах [used]: уже продлённые другим запросом, результат идущего продления
    /// или нового; `nil` — сеанса нет или продлить не удалось.
    private func refreshed(after used: Tokens) async -> Tokens? {
        guard let tokens else {
            return nil
        }
        if tokens != used {
            return tokens
        }
        if let refreshing {
            return await refreshing.value
        }
        let task = Task { await refresh(used.refreshToken) }
        refreshing = task
        let result = await task.value
        refreshing = nil
        return result
    }

    /// Продлевает сеанс токеном [refreshToken]; `nil` — не удалось.
    private func refresh(_ refreshToken: String) async -> Tokens? {
        let api = URLSessionCabinetApi(client: ApiClient(baseURL: baseURL, transport: self))
        switch await api.mobileRefresh(body: ClientAppRefreshRequest(refreshToken: refreshToken)) {
        case .success(let response):
            let fresh = Tokens(accessToken: response.accessToken, refreshToken: response.refreshToken)
            signIn(fresh)
            return fresh
        case .failure(.unauthenticated):
            endSession()
        case .failure(.business(let status, _, _)) where status != 429:
            endSession()
        case .failure(.business), .failure(.unavailable), .failure(.contract):
            break
        }
        return nil
    }

    /// Удаляет сеанс после отказа сервера в продлении и сообщает об этом приложению.
    private func endSession() {
        signOut()
        signedOutContinuation.yield()
    }
}
