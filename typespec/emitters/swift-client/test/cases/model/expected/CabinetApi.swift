// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

/// Клиентский API Cabinet: метод на операцию спеки, ошибки — значения `ApiError`.
protocol CabinetApi: Sendable {
    func detail(id: ItemId) async -> ApiResult<Item>
}

/// `CabinetApi` поверх транспорта: адрес, токен доступа и заголовки добавляет `ApiTransport`.
struct URLSessionCabinetApi: CabinetApi {
    let client: ApiClient

    func detail(id: ItemId) async -> ApiResult<Item> {
        await client.json(.get, "items/detail", query: [
            queryItem("id", id.value),
        ])
    }
}
