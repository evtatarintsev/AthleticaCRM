// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

/// Клиентский API Cabinet: метод на операцию спеки, ошибки — значения `ApiError`.
protocol CabinetApi: Sendable {
    func connect(body: ConnectRequest) async -> ApiResult<Void>

    func login(body: ConnectRequest) async -> ApiResult<Tokens>

    func policy() async -> ApiResult<Tokens>

    func upload(orgId: OrgId, note: String, size: Int, file: UploadFile) async -> ApiResult<Void>

    func week(orgId: OrgId, count: Int, weekOf: LocalDate?) async -> ApiResult<Week>
}

/// `CabinetApi` поверх транспорта: адрес, токен доступа и заголовки добавляет `ApiTransport`.
struct URLSessionCabinetApi: CabinetApi {
    let client: ApiClient

    func connect(body: ConnectRequest) async -> ApiResult<Void> {
        await client.void(.post, "items/connect", body: .json(body))
    }

    func login(body: ConnectRequest) async -> ApiResult<Tokens> {
        await client.json(.post, "auth/login", body: .json(body), authorized: false)
    }

    func policy() async -> ApiResult<Tokens> {
        await client.json(.get, "auth/policy", authorized: false)
    }

    func upload(orgId: OrgId, note: String, size: Int, file: UploadFile) async -> ApiResult<Void> {
        var form = MultipartForm()
        form.append("orgId", orgId.value)
        form.append("note", note)
        form.append("size", size)
        form.append("file", file)
        return await client.void(.post, "items/upload", body: .multipart(form))
    }

    func week(orgId: OrgId, count: Int, weekOf: LocalDate?) async -> ApiResult<Week> {
        await client.json(.get, "items/week", query: [
            queryItem("orgId", orgId.value),
            queryItem("count", count),
            queryItem("weekOf", weekOf),
        ])
    }
}
