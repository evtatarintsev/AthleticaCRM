// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

/// Результат вызова API: значение или ошибка. Ошибки — значения, а не исключения.
enum ApiResult<T: Sendable>: Sendable {
    /// Успешный ответ со значением.
    case success(T)
    /// Неуспешный вызов с ошибкой.
    case failure(ApiError)
}

/// Ошибка вызова API; места обработки разбирают варианты исчерпывающим `switch`.
enum ApiError: Error, Hashable, Sendable {
    /// Сервер отклонил запрос (4xx) с кодом `status`: `code` и `message` из `ErrorResponse`, пустые без него.
    case business(status: Int, code: String, message: String)
    /// Нет действующего сеанса: 401, и обновить сеанс не удалось.
    case unauthenticated
    /// Сеть недоступна или сервер ответил 5xx.
    case unavailable
    /// Ответ эндпоинта `endpoint` не совпал с контрактом: `details`.
    case contract(endpoint: String, details: String)
}

/// Отправка запроса: `authorized` — нужен ли токен доступа (у операций `NoAuth` его нет, и их 401 не обновляет сеанс).
protocol ApiTransport: Sendable {
    /// Ответ на запрос `request`; бросает, если ответа нет (сеть, отмена).
    func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse)
}

/// HTTP-метод операции.
enum HttpMethod: String, Sendable {
    case get = "GET"
    case post = "POST"
    case put = "PUT"
    case patch = "PATCH"
    case delete = "DELETE"
    case head = "HEAD"
}

/// Тело запроса: JSON или multipart-форма.
enum RequestBody: Sendable {
    case json(any Encodable & Sendable)
    case multipart(MultipartForm)
}

/// Файл multipart-части: имя `fileName`, тип `contentType` и содержимое `data` в памяти — тело можно отправить повторно.
struct UploadFile: Sendable {
    let fileName: String
    let contentType: String
    let data: Data
}

/// Значение, которое передаётся текстом: параметр запроса или поле формы.
protocol ApiText {
    /// Текст значения в запросе.
    var apiText: String { get }
}

extension String: ApiText {
    var apiText: String { self }
}

extension Int: ApiText {
    var apiText: String { String(self) }
}

extension Int64: ApiText {
    var apiText: String { String(self) }
}

extension Float: ApiText {
    var apiText: String { String(self) }
}

extension Double: ApiText {
    var apiText: String { String(self) }
}

extension Bool: ApiText {
    var apiText: String { String(self) }
}

extension Date: ApiText {
    var apiText: String { formatted(.iso8601) }
}

/// Параметр запроса `name`; `nil` для отсутствующего значения — такой параметр не передаётся.
func queryItem(_ name: String, _ value: (any ApiText)?) -> URLQueryItem? {
    value.map { URLQueryItem(name: name, value: $0.apiText) }
}

/// Тело `multipart/form-data`, собранное в памяти.
struct MultipartForm: Sendable {
    /// Граница частей.
    let boundary = "Boundary-\(UUID().uuidString)"
    /// Части без завершающей границы.
    private(set) var parts = Data()

    /// Добавляет текстовое поле `name`.
    mutating func append(_ name: String, _ value: some ApiText) {
        parts.append(Data("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(name)\"\r\n\r\n\(value.apiText)\r\n".utf8))
    }

    /// Добавляет файл `file` под именем `name`.
    mutating func append(_ name: String, _ file: UploadFile) {
        let fileName = file.fileName.replacingOccurrences(of: "\"", with: "")
        parts.append(Data("--\(boundary)\r\nContent-Disposition: form-data; name=\"\(name)\"; filename=\"\(fileName)\"\r\n".utf8))
        parts.append(Data("Content-Type: \(file.contentType)\r\n\r\n".utf8))
        parts.append(file.data)
        parts.append(Data("\r\n".utf8))
    }

    /// Готовое тело с завершающей границей.
    var body: Data { parts + Data("--\(boundary)--\r\n".utf8) }
}

/// Вызовы операций: базовый адрес `baseURL` (`…/api/`) и транспорт `transport`.
struct ApiClient: Sendable {
    let baseURL: URL
    let transport: any ApiTransport

    /// Ответ операции с JSON-телом типа `T`.
    func json<T: Decodable & Sendable>(
        _ method: HttpMethod, _ path: String, query: [URLQueryItem?] = [], body: RequestBody? = nil, authorized: Bool = true
    ) async -> ApiResult<T> {
        switch await send(method, path, query, body, authorized) {
        case .failure(let error):
            return .failure(error)
        case .success(let data):
            do {
                return .success(try apiDecoder().decode(T.self, from: data))
            } catch {
                return .failure(.contract(endpoint: path, details: String(describing: error)))
            }
        }
    }

    /// Ответ операции без тела ответа.
    func void(
        _ method: HttpMethod, _ path: String, query: [URLQueryItem?] = [], body: RequestBody? = nil, authorized: Bool = true
    ) async -> ApiResult<Void> {
        switch await send(method, path, query, body, authorized) {
        case .failure(let error): .failure(error)
        case .success: .success(())
        }
    }

    private func send(
        _ method: HttpMethod, _ path: String, _ query: [URLQueryItem?], _ body: RequestBody?, _ authorized: Bool
    ) async -> ApiResult<Data> {
        var url = baseURL.appending(path: path)
        let items = query.compactMap { $0 }
        if !items.isEmpty {
            url.append(queryItems: items)
        }
        var request = URLRequest(url: url)
        request.httpMethod = method.rawValue
        switch body {
        case .json(let value):
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            do {
                request.httpBody = try apiEncoder().encode(value)
            } catch {
                return .failure(.contract(endpoint: path, details: String(describing: error)))
            }
        case .multipart(let form):
            request.setValue("multipart/form-data; boundary=\(form.boundary)", forHTTPHeaderField: "Content-Type")
            request.httpBody = form.body
        case nil:
            break
        }
        let data: Data
        let response: HTTPURLResponse
        do {
            (data, response) = try await transport.send(request, authorized: authorized)
        } catch {
            return .failure(.unavailable)
        }
        if (200..<300).contains(response.statusCode) {
            return .success(data)
        }
        return .failure(apiFailure(status: response.statusCode, body: data))
    }
}

/// Ошибка по неуспешному ответу со статусом `status` и телом `body`.
func apiFailure(status: Int, body: Data) -> ApiError {
    if status == 401 {
        return .unauthenticated
    }
    guard (400..<500).contains(status) else {
        return .unavailable
    }
    let object = (try? JSONSerialization.jsonObject(with: body)) as? [String: Any]
    return .business(status: status, code: object?["code"] as? String ?? "", message: object?["message"] as? String ?? "")
}

/// JSON-декодер ответов: момент времени — ISO 8601 с долями секунды и без.
func apiDecoder() -> JSONDecoder {
    let decoder = JSONDecoder()
    decoder.dateDecodingStrategy = .custom { decoder in
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        if let date = try? Date.ISO8601FormatStyle(includingFractionalSeconds: true).parse(text) {
            return date
        }
        if let date = try? Date.ISO8601FormatStyle().parse(text) {
            return date
        }
        throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не ISO 8601: \(text)")
    }
    return decoder
}

/// JSON-кодировщик тел запросов: момент времени — ISO 8601.
func apiEncoder() -> JSONEncoder {
    let encoder = JSONEncoder()
    encoder.dateEncodingStrategy = .iso8601
    return encoder
}

/// Дата без времени и пояса, в JSON — `YYYY-MM-DD`.
struct LocalDate: Codable, Hashable, Comparable, Sendable, CustomStringConvertible, ApiText {
    let year: Int
    let month: Int
    let day: Int

    init(year: Int, month: Int, day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }

    /// Дата из текста `YYYY-MM-DD`; `nil`, если текст не такой.
    init?(_ text: String) {
        let parts = text.split(separator: "-", omittingEmptySubsequences: false)
        guard parts.count == 3, parts[0].count == 4, parts[1].count == 2, parts[2].count == 2,
            let year = Int(parts[0]), let month = Int(parts[1]), let day = Int(parts[2]),
            (1...12).contains(month), (1...31).contains(day)
        else {
            return nil
        }
        self.init(year: year, month: month, day: day)
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let date = LocalDate(text) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не дата YYYY-MM-DD: \(text)")
        }
        self = date
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(description)
    }

    var description: String {
        String(format: "%04d-%02d-%02d", year, month, day)
    }

    var apiText: String { description }

    /// Компоненты даты для `Calendar`.
    var components: DateComponents {
        DateComponents(year: year, month: month, day: day)
    }

    static func < (lhs: LocalDate, rhs: LocalDate) -> Bool {
        (lhs.year, lhs.month, lhs.day) < (rhs.year, rhs.month, rhs.day)
    }
}

/// Время суток без даты и пояса, в JSON — `HH:mm` или `HH:mm:ss` (доли секунды отбрасываются).
struct LocalTime: Codable, Hashable, Comparable, Sendable, CustomStringConvertible, ApiText {
    let hour: Int
    let minute: Int
    let second: Int

    init(hour: Int, minute: Int, second: Int = 0) {
        self.hour = hour
        self.minute = minute
        self.second = second
    }

    /// Время из текста `HH:mm[:ss[.доли]]`; `nil`, если текст не такой.
    init?(_ text: String) {
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        guard (2...3).contains(parts.count), parts[0].count == 2, parts[1].count == 2,
            let hour = Int(parts[0]), let minute = Int(parts[1]), (0..<24).contains(hour), (0..<60).contains(minute)
        else {
            return nil
        }
        var second = 0
        if parts.count == 3 {
            let whole = parts[2].split(separator: ".", maxSplits: 1, omittingEmptySubsequences: false)[0]
            guard whole.count == 2, let s = Int(whole), (0..<60).contains(s) else {
                return nil
            }
            second = s
        }
        self.init(hour: hour, minute: minute, second: second)
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        guard let time = LocalTime(text) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "Не время HH:mm[:ss]: \(text)")
        }
        self = time
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(description)
    }

    var description: String {
        second == 0 ? String(format: "%02d:%02d", hour, minute) : String(format: "%02d:%02d:%02d", hour, minute, second)
    }

    var apiText: String { description }

    /// Компоненты времени для `Calendar`.
    var components: DateComponents {
        DateComponents(hour: hour, minute: minute, second: second)
    }

    static func < (lhs: LocalTime, rhs: LocalTime) -> Bool {
        (lhs.hour, lhs.minute, lhs.second) < (rhs.hour, rhs.minute, rhs.second)
    }
}
