// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

enum Currency: String, Codable, Hashable, Sendable {
    case rub = "RUB"
    case usd = "USD"
}

struct Item: Codable, Hashable, Sendable {
    /// Идентификатор.
    let id: ItemId
    var ref: String?
    let note: String
    let slug: String
    let count: Int
    let total: Int64
    let ratio: Double
    let done: Bool
    let day: LocalDate
    let at: Date
    let time: LocalTime
    let price: Money
    let state: State
    var period: Period?
    let tags: [Tag]
    let labels: [String: String]
    var limit: Int = 20
    var title: String? = nil
    var kind: Period = .lastMonth
}

extension Item {
    enum CodingKeys: String, CodingKey {
        case id
        case ref
        case note
        case slug
        case count
        case total
        case ratio
        case done
        case day
        case at
        case time
        case price
        case state
        case period
        case tags
        case labels
        case limit
        case title
        case kind
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(ItemId.self, forKey: .id)
        ref = try container.decodeIfPresent(String.self, forKey: .ref)
        note = try container.decode(String.self, forKey: .note)
        slug = try container.decode(String.self, forKey: .slug)
        count = try container.decode(Int.self, forKey: .count)
        total = try container.decode(Int64.self, forKey: .total)
        ratio = try container.decode(Double.self, forKey: .ratio)
        done = try container.decode(Bool.self, forKey: .done)
        day = try container.decode(LocalDate.self, forKey: .day)
        at = try container.decode(Date.self, forKey: .at)
        time = try container.decode(LocalTime.self, forKey: .time)
        price = try container.decode(Money.self, forKey: .price)
        state = try container.decode(State.self, forKey: .state)
        period = try container.decodeIfPresent(Period.self, forKey: .period)
        tags = try container.decode([Tag].self, forKey: .tags)
        labels = try container.decode([String: String].self, forKey: .labels)
        limit = try container.decodeIfPresent(Int.self, forKey: .limit) ?? 20
        title = try container.decodeIfPresent(String.self, forKey: .title)
        kind = try container.decodeIfPresent(Period.self, forKey: .kind) ?? .lastMonth
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(id, forKey: .id)
        try container.encode(ref, forKey: .ref)
        try container.encode(note, forKey: .note)
        try container.encode(slug, forKey: .slug)
        try container.encode(count, forKey: .count)
        try container.encode(total, forKey: .total)
        try container.encode(ratio, forKey: .ratio)
        try container.encode(done, forKey: .done)
        try container.encode(day, forKey: .day)
        try container.encode(at, forKey: .at)
        try container.encode(time, forKey: .time)
        try container.encode(price, forKey: .price)
        try container.encode(state, forKey: .state)
        try container.encode(period, forKey: .period)
        try container.encode(tags, forKey: .tags)
        try container.encode(labels, forKey: .labels)
        try container.encode(limit, forKey: .limit)
        try container.encodeIfPresent(title, forKey: .title)
        try container.encode(kind, forKey: .kind)
    }
}

struct ItemId: Codable, Hashable, Sendable {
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

/// Сумма в минорных единицах.
struct Money: Codable, Hashable, Sendable {
    let minorUnits: Int64
    let currency: Currency
}

enum Period: String, Codable, Hashable, Sendable {
    case lastMonth = "last-month"
    case last30Days = "30d"
}

/// Состояние элемента.
enum State: Codable, Hashable, Sendable {
    case expired(StateExpired)
    case missing(StateMissing)

    private enum Discriminator: String, CodingKey {
        case type = "type"
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Discriminator.self)
        let tag = try container.decode(String.self, forKey: .type)
        switch tag {
        case "expired": self = .expired(try StateExpired(from: decoder))
        case "missing": self = .missing(try StateMissing(from: decoder))
        default:
            throw DecodingError.dataCorruptedError(forKey: .type, in: container, debugDescription: "Неизвестный вариант \(tag)")
        }
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: Discriminator.self)
        switch self {
        case .expired(let value):
            try container.encode("expired", forKey: .type)
            try value.encode(to: encoder)
        case .missing(let value):
            try container.encode("missing", forKey: .type)
            try value.encode(to: encoder)
        }
    }
}

struct StateExpired: Codable, Hashable, Sendable {
    let until: LocalDate
}

struct StateMissing: Codable, Hashable, Sendable {
}

struct Tag: Codable, Hashable, Sendable {
    let name: String
    var color: String?
}
