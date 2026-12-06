import Foundation

@testable import Cabinet

/// Подменный транспорт: записывает запросы и отвечает функцией [respond] от запроса и его номера.
actor FakeTransport: ApiTransport {
    /// Полученные запросы по порядку.
    private(set) var requests: [URLRequest] = []
    private let respond: @Sendable (URLRequest, Int) throws -> (Int, String)

    init(_ respond: @escaping @Sendable (URLRequest, Int) throws -> (Int, String)) {
        self.respond = respond
    }

    /// Транспорт, отвечающий по очереди ответами [responses] (статус и тело).
    init(queue responses: [(Int, String)]) {
        self.init { _, index in responses[index] }
    }

    func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse) {
        let index = requests.count
        requests.append(request)
        let (status, body) = try respond(request, index)
        let response = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: nil, headerFields: nil)!
        return (Data(body.utf8), response)
    }

    /// Пути запросов от базового адреса.
    var paths: [String] { requests.map { $0.url!.path() } }

    /// Заголовки `Authorization` запросов.
    var bearers: [String?] { requests.map { $0.value(forHTTPHeaderField: "Authorization") } }
}

/// Базовый адрес API в тестах.
let testBaseURL = URL(string: "http://test/api/")!

/// API кабинета над транспортом [transport].
func testApi(_ transport: any ApiTransport) -> any CabinetApi {
    URLSessionCabinetApi(client: ApiClient(baseURL: testBaseURL, transport: transport))
}
