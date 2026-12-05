import Foundation
import Testing

@testable import Cabinet

/// Ответ профилей с полем, которого нет в контракте.
private let profiles = #"{"profiles":[],"newInvitations":0,"addedLater":true}"#
/// Ответ продления сеанса.
private let refreshed = #"{"accessToken":"a2","refreshToken":"r2"}"#

struct AuthorizedTransportTests {
    let sessions = InMemorySessionStore(Tokens(accessToken: "a1", refreshToken: "r1"))

    /// Транспорт кабинета над подменным [fake].
    func transport(_ fake: FakeTransport) -> AuthorizedTransport {
        AuthorizedTransport(
            base: fake, baseURL: testBaseURL, sessions: sessions,
            userAgent: "Athletica/0.1 (iPhone; iOS 27.0; iPhone17,3)",
            language: "en")
    }

    @Test func `401 без WWW-Authenticate — refresh и повтор запроса`() async throws {
        let fake = FakeTransport(queue: [(401, "Unauthorized"), (200, refreshed), (200, profiles)])
        let result = await testApi(transport(fake)).profiles()

        guard case .success = result else {
            Issue.record("ожидался успех: \(result)")
            return
        }
        #expect(
            await fake.paths == [
                "/api/client-app/profiles", "/api/client-app/auth/mobile/refresh", "/api/client-app/profiles",
            ])
        #expect(await fake.bearers == ["Bearer a1", nil, "Bearer a2"])
        #expect(sessions.load() == Tokens(accessToken: "a2", refreshToken: "r2"))
        let first = try #require(await fake.requests.first)
        #expect(first.value(forHTTPHeaderField: "User-Agent") == "Athletica/0.1 (iPhone; iOS 27.0; iPhone17,3)")
        #expect(first.value(forHTTPHeaderField: "Accept-Language") == "en")
    }

    @Test func `повтор multipart после refresh несёт то же тело`() async throws {
        let fake = FakeTransport(queue: [(401, ""), (200, refreshed), (200, "{}")])
        let file = UploadFile(fileName: "a.pdf", contentType: "application/pdf", data: Data("%PDF".utf8))
        _ = await testApi(transport(fake)).medicalCertificateUpload(
            orgId: OrgId("o"), clientId: ClientId("c"), file: file)

        let requests = await fake.requests
        #expect(requests.count == 3)
        #expect(requests[2].httpBody == requests[0].httpBody)
        #expect(requests[2].httpBody?.isEmpty == false)
    }

    @Test func `сбой сети при продлении сеанс не трогает`() async {
        let fake = FakeTransport { request, _ in
            if request.url!.path().hasSuffix("refresh") {
                throw URLError(.notConnectedToInternet)
            }
            return (401, "")
        }
        let transport = transport(fake)
        let result = await testApi(transport).profiles()

        #expect(result.error == .unauthenticated)
        #expect(sessions.load() == Tokens(accessToken: "a1", refreshToken: "r1"))
        #expect(await transport.isSignedIn)
    }

    @Test func `429 при продлении сеанс не трогает`() async {
        let fake = FakeTransport(queue: [(401, ""), (429, "")])
        _ = await testApi(transport(fake)).profiles()

        #expect(sessions.load() != nil)
    }

    @Test func `два параллельных 401 — один refresh`() async {
        let fake = FakeTransport { request, _ in
            if request.url!.path().hasSuffix("refresh") {
                return (200, refreshed)
            }
            return request.value(forHTTPHeaderField: "Authorization") == "Bearer a2" ? (200, profiles) : (401, "")
        }
        let api = testApi(transport(fake))
        async let first = api.profiles()
        async let second = api.profiles()
        let results = await [first, second]

        #expect(results.allSatisfy { $0.error == nil })
        #expect(await fake.paths.filter { $0.hasSuffix("refresh") }.count == 1)
    }

    @Test func `отказ в продлении удаляет сеанс и сообщает о выходе`() async {
        let fake = FakeTransport(queue: [(401, ""), (401, "")])
        let transport = transport(fake)
        let result = await testApi(transport).profiles()

        #expect(result.error == .unauthenticated)
        #expect(sessions.load() == nil)
        #expect(!(await transport.isSignedIn))
        var events = transport.signedOut.makeAsyncIterator()
        #expect(await events.next() != nil)
    }

    @Test func `бизнес-ошибка при продлении удаляет сеанс`() async {
        let fake = FakeTransport(queue: [(401, ""), (400, #"{"code":"CLIENT_APP_SESSION_REVOKED","message":"x"}"#)])
        _ = await testApi(transport(fake)).profiles()

        #expect(sessions.load() == nil)
    }

    @Test func `выход, затем вход — запрос идёт с новым токеном`() async {
        let fake = FakeTransport(queue: [(200, profiles), (200, profiles)])
        let transport = transport(fake)
        let api = testApi(transport)
        _ = await api.profiles()

        await transport.signOut()
        await transport.signIn(Tokens(accessToken: "b1", refreshToken: "s1"))
        _ = await api.profiles()

        #expect(await fake.bearers == ["Bearer a1", "Bearer b1"])
        #expect(sessions.load() == Tokens(accessToken: "b1", refreshToken: "s1"))
    }

    @Test func `операция без авторизации идёт без токена и не продлевает сеанс на 401`() async {
        let fake = FakeTransport(queue: [(401, "")])
        let result = await testApi(transport(fake)).privacyPolicy()

        #expect(result.error == .unauthenticated)
        #expect(await fake.bearers == [nil])
        #expect(sessions.load() != nil)
    }

    @Test func `бизнес-ошибка отдаёт код и сообщение`() async {
        let fake = FakeTransport(queue: [
            (400, #"{"code":"CLIENT_APP_CODE_INVALID","message":"Неверный код","fields":null}"#)
        ])
        let result = await testApi(transport(fake)).profiles()

        #expect(result.error == .business(status: 400, code: "CLIENT_APP_CODE_INVALID", message: "Неверный код"))
    }
}

extension ApiResult {
    /// Ошибка результата или `nil` при успехе.
    var error: ApiError? {
        if case .failure(let error) = self {
            return error
        }
        return nil
    }
}
