// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

struct ConnectRequest: Codable, Hashable, Sendable {
    let orgId: OrgId
}

struct OrgId: Codable, Hashable, Sendable {
    let value: String

    init(_ value: String) {
        self.value = value
    }

    init(from decoder: any Decoder) throws {
        value = try decoder.singleValueContainer().decode(String.self)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(value)
    }
}

struct Tokens: Codable, Hashable, Sendable {
    let accessToken: String
}

struct Week: Codable, Hashable, Sendable {
    let start: LocalDate
}
