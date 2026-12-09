// Сгенерировано эмиттером typespec-swift-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.
// swift-format-ignore-file

import Foundation

enum AttendancePresence: String, Codable, Hashable, Sendable {
    case present = "PRESENT"
    case absent = "ABSENT"
}

struct ClientAppAbsenceNoticeRequest: Codable, Hashable, Sendable {
    let orgId: OrgId
    let clientId: ClientId
    let sessionId: SessionId
}

struct ClientAppBalanceEntrySchema: Codable, Hashable, Sendable {
    let id: LedgerTransactionId
    let occurredOn: LocalDate
    let kind: LedgerKind
    let amount: Money
}

struct ClientAppBalanceResponse: Codable, Hashable, Sendable {
    let balance: Money
    let unpaidSessions: Int
    let entries: [ClientAppBalanceEntrySchema]
}

struct ClientAppDocumentResponse: Codable, Hashable, Sendable {
    let markdown: String
}

struct ClientAppHomeResponse: Codable, Hashable, Sendable {
    let clientName: String
    let orgName: String
}

struct ClientAppInvitationRequest: Codable, Hashable, Sendable {
    let orgId: OrgId
}

struct ClientAppInvitationSchema: Codable, Hashable, Sendable {
    let orgId: OrgId
    let orgName: String
    let invitedAt: Date
    let clientCount: Int
}

struct ClientAppInvitationsResponse: Codable, Hashable, Sendable {
    let invitations: [ClientAppInvitationSchema]
}

struct ClientAppLoginRequest: Codable, Hashable, Sendable {
    let phone: String
    var code: String? = nil
    var acceptedTermsVersion: String? = nil
    var callSecret: String? = nil
}

extension ClientAppLoginRequest {
    enum CodingKeys: String, CodingKey {
        case phone
        case code
        case acceptedTermsVersion
        case callSecret
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        phone = try container.decode(String.self, forKey: .phone)
        code = try container.decodeIfPresent(String.self, forKey: .code)
        acceptedTermsVersion = try container.decodeIfPresent(String.self, forKey: .acceptedTermsVersion)
        callSecret = try container.decodeIfPresent(String.self, forKey: .callSecret)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(phone, forKey: .phone)
        try container.encodeIfPresent(code, forKey: .code)
        try container.encodeIfPresent(acceptedTermsVersion, forKey: .acceptedTermsVersion)
        try container.encodeIfPresent(callSecret, forKey: .callSecret)
    }
}

struct ClientAppMedicalCertificateResponse: Codable, Hashable, Sendable {
    var certificate: MedicalCertificateSchema?
}

extension ClientAppMedicalCertificateResponse {
    enum CodingKeys: String, CodingKey {
        case certificate
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        certificate = try container.decodeIfPresent(MedicalCertificateSchema.self, forKey: .certificate)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(certificate, forKey: .certificate)
    }
}

struct ClientAppMembershipDebitSchema: Codable, Hashable, Sendable {
    let sessionId: SessionId
    let sessionDate: LocalDate
    var groupName: String?
}

extension ClientAppMembershipDebitSchema {
    enum CodingKeys: String, CodingKey {
        case sessionId
        case sessionDate
        case groupName
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        sessionId = try container.decode(SessionId.self, forKey: .sessionId)
        sessionDate = try container.decode(LocalDate.self, forKey: .sessionDate)
        groupName = try container.decodeIfPresent(String.self, forKey: .groupName)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(sessionId, forKey: .sessionId)
        try container.encode(sessionDate, forKey: .sessionDate)
        try container.encode(groupName, forKey: .groupName)
    }
}

struct ClientAppMembershipFreezeSchema: Codable, Hashable, Sendable {
    let startDate: LocalDate
    let endDate: LocalDate
}

struct ClientAppMembershipSchema: Codable, Hashable, Sendable {
    let id: MembershipId
    let name: String
    let state: ClientAppMembershipState
    var sessionsTotal: Int?
    var sessionsRemaining: Int?
    var startDate: LocalDate?
    var endDate: LocalDate?
    var activateOn: LocalDate?
    let endingSoon: [EndingSoonReason]
    let ended: Bool
    var freeze: ClientAppMembershipFreezeSchema?
    var closedOn: LocalDate?
    let debits: [ClientAppMembershipDebitSchema]
}

extension ClientAppMembershipSchema {
    enum CodingKeys: String, CodingKey {
        case id
        case name
        case state
        case sessionsTotal
        case sessionsRemaining
        case startDate
        case endDate
        case activateOn
        case endingSoon
        case ended
        case freeze
        case closedOn
        case debits
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(MembershipId.self, forKey: .id)
        name = try container.decode(String.self, forKey: .name)
        state = try container.decode(ClientAppMembershipState.self, forKey: .state)
        sessionsTotal = try container.decodeIfPresent(Int.self, forKey: .sessionsTotal)
        sessionsRemaining = try container.decodeIfPresent(Int.self, forKey: .sessionsRemaining)
        startDate = try container.decodeIfPresent(LocalDate.self, forKey: .startDate)
        endDate = try container.decodeIfPresent(LocalDate.self, forKey: .endDate)
        activateOn = try container.decodeIfPresent(LocalDate.self, forKey: .activateOn)
        endingSoon = try container.decode([EndingSoonReason].self, forKey: .endingSoon)
        ended = try container.decode(Bool.self, forKey: .ended)
        freeze = try container.decodeIfPresent(ClientAppMembershipFreezeSchema.self, forKey: .freeze)
        closedOn = try container.decodeIfPresent(LocalDate.self, forKey: .closedOn)
        debits = try container.decode([ClientAppMembershipDebitSchema].self, forKey: .debits)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(id, forKey: .id)
        try container.encode(name, forKey: .name)
        try container.encode(state, forKey: .state)
        try container.encode(sessionsTotal, forKey: .sessionsTotal)
        try container.encode(sessionsRemaining, forKey: .sessionsRemaining)
        try container.encode(startDate, forKey: .startDate)
        try container.encode(endDate, forKey: .endDate)
        try container.encode(activateOn, forKey: .activateOn)
        try container.encode(endingSoon, forKey: .endingSoon)
        try container.encode(ended, forKey: .ended)
        try container.encode(freeze, forKey: .freeze)
        try container.encode(closedOn, forKey: .closedOn)
        try container.encode(debits, forKey: .debits)
    }
}

enum ClientAppMembershipState: String, Codable, Hashable, Sendable {
    case inactive = "INACTIVE"
    case active = "ACTIVE"
    case closed = "CLOSED"
    case revoked = "REVOKED"
}

struct ClientAppMembershipsResponse: Codable, Hashable, Sendable {
    let memberships: [ClientAppMembershipSchema]
}

struct ClientAppMovedFromSchema: Codable, Hashable, Sendable {
    let date: LocalDate
    let startTime: LocalTime
}

struct ClientAppProfileSchema: Codable, Hashable, Sendable {
    let orgId: OrgId
    let orgName: String
    let clientId: ClientId
    let clientName: String
}

struct ClientAppProfilesResponse: Codable, Hashable, Sendable {
    let profiles: [ClientAppProfileSchema]
    let newInvitations: Int
}

struct ClientAppRefreshRequest: Codable, Hashable, Sendable {
    let refreshToken: String
}

struct ClientAppRequestCallRequest: Codable, Hashable, Sendable {
    let phone: String
}

struct ClientAppRequestCallResponse: Codable, Hashable, Sendable {
    let started: Bool
    let retryAfterSeconds: Int64
    var callPhone: String?
    var callPhoneHtml: String?
    let expiresInSeconds: Int64
    let termsVersion: String
    var callSecret: String?
}

extension ClientAppRequestCallResponse {
    enum CodingKeys: String, CodingKey {
        case started
        case retryAfterSeconds
        case callPhone
        case callPhoneHtml
        case expiresInSeconds
        case termsVersion
        case callSecret
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        started = try container.decode(Bool.self, forKey: .started)
        retryAfterSeconds = try container.decode(Int64.self, forKey: .retryAfterSeconds)
        callPhone = try container.decodeIfPresent(String.self, forKey: .callPhone)
        callPhoneHtml = try container.decodeIfPresent(String.self, forKey: .callPhoneHtml)
        expiresInSeconds = try container.decode(Int64.self, forKey: .expiresInSeconds)
        termsVersion = try container.decode(String.self, forKey: .termsVersion)
        callSecret = try container.decodeIfPresent(String.self, forKey: .callSecret)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(started, forKey: .started)
        try container.encode(retryAfterSeconds, forKey: .retryAfterSeconds)
        try container.encode(callPhone, forKey: .callPhone)
        try container.encode(callPhoneHtml, forKey: .callPhoneHtml)
        try container.encode(expiresInSeconds, forKey: .expiresInSeconds)
        try container.encode(termsVersion, forKey: .termsVersion)
        try container.encode(callSecret, forKey: .callSecret)
    }
}

struct ClientAppRequestCodeRequest: Codable, Hashable, Sendable {
    let phone: String
}

struct ClientAppRequestCodeResponse: Codable, Hashable, Sendable {
    let sent: Bool
    let retryAfterSeconds: Int64
    let termsVersion: String
}

struct ClientAppScheduleResponse: Codable, Hashable, Sendable {
    let weekStart: LocalDate
    let today: LocalDate
    let sessions: [ClientAppScheduleSessionSchema]
    var next: ClientAppScheduleSessionSchema?
}

extension ClientAppScheduleResponse {
    enum CodingKeys: String, CodingKey {
        case weekStart
        case today
        case sessions
        case next
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        weekStart = try container.decode(LocalDate.self, forKey: .weekStart)
        today = try container.decode(LocalDate.self, forKey: .today)
        sessions = try container.decode([ClientAppScheduleSessionSchema].self, forKey: .sessions)
        next = try container.decodeIfPresent(ClientAppScheduleSessionSchema.self, forKey: .next)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(weekStart, forKey: .weekStart)
        try container.encode(today, forKey: .today)
        try container.encode(sessions, forKey: .sessions)
        try container.encode(next, forKey: .next)
    }
}

struct ClientAppScheduleSessionSchema: Codable, Hashable, Sendable {
    let sessionId: SessionId
    let date: LocalDate
    let startTime: LocalTime
    let endTime: LocalTime
    var groupName: String?
    let hallName: String
    let coaches: [String]
    let status: SessionStatus
    var movedFrom: ClientAppMovedFromSchema?
    let hasStarted: Bool
    var absenceNoticeAt: Date?
}

extension ClientAppScheduleSessionSchema {
    enum CodingKeys: String, CodingKey {
        case sessionId
        case date
        case startTime
        case endTime
        case groupName
        case hallName
        case coaches
        case status
        case movedFrom
        case hasStarted
        case absenceNoticeAt
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        sessionId = try container.decode(SessionId.self, forKey: .sessionId)
        date = try container.decode(LocalDate.self, forKey: .date)
        startTime = try container.decode(LocalTime.self, forKey: .startTime)
        endTime = try container.decode(LocalTime.self, forKey: .endTime)
        groupName = try container.decodeIfPresent(String.self, forKey: .groupName)
        hallName = try container.decode(String.self, forKey: .hallName)
        coaches = try container.decode([String].self, forKey: .coaches)
        status = try container.decode(SessionStatus.self, forKey: .status)
        movedFrom = try container.decodeIfPresent(ClientAppMovedFromSchema.self, forKey: .movedFrom)
        hasStarted = try container.decode(Bool.self, forKey: .hasStarted)
        absenceNoticeAt = try container.decodeIfPresent(Date.self, forKey: .absenceNoticeAt)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(sessionId, forKey: .sessionId)
        try container.encode(date, forKey: .date)
        try container.encode(startTime, forKey: .startTime)
        try container.encode(endTime, forKey: .endTime)
        try container.encode(groupName, forKey: .groupName)
        try container.encode(hallName, forKey: .hallName)
        try container.encode(coaches, forKey: .coaches)
        try container.encode(status, forKey: .status)
        try container.encode(movedFrom, forKey: .movedFrom)
        try container.encode(hasStarted, forKey: .hasStarted)
        try container.encode(absenceNoticeAt, forKey: .absenceNoticeAt)
    }
}

struct ClientAppSessionId: Codable, Hashable, Sendable {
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

struct ClientAppSessionSchema: Codable, Hashable, Sendable {
    let id: ClientAppSessionId
    var browser: String?
    var os: String?
    let platform: DevicePlatform
    var ip: String?
    let createdAt: Date
    let lastSeenAt: Date
    let current: Bool
}

extension ClientAppSessionSchema {
    enum CodingKeys: String, CodingKey {
        case id
        case browser
        case os
        case platform
        case ip
        case createdAt
        case lastSeenAt
        case current
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(ClientAppSessionId.self, forKey: .id)
        browser = try container.decodeIfPresent(String.self, forKey: .browser)
        os = try container.decodeIfPresent(String.self, forKey: .os)
        platform = try container.decode(DevicePlatform.self, forKey: .platform)
        ip = try container.decodeIfPresent(String.self, forKey: .ip)
        createdAt = try container.decode(Date.self, forKey: .createdAt)
        lastSeenAt = try container.decode(Date.self, forKey: .lastSeenAt)
        current = try container.decode(Bool.self, forKey: .current)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(id, forKey: .id)
        try container.encode(browser, forKey: .browser)
        try container.encode(os, forKey: .os)
        try container.encode(platform, forKey: .platform)
        try container.encode(ip, forKey: .ip)
        try container.encode(createdAt, forKey: .createdAt)
        try container.encode(lastSeenAt, forKey: .lastSeenAt)
        try container.encode(current, forKey: .current)
    }
}

struct ClientAppSessionsResponse: Codable, Hashable, Sendable {
    let sessions: [ClientAppSessionSchema]
    let phone: String
}

struct ClientAppTerminateSessionRequest: Codable, Hashable, Sendable {
    let sessionId: ClientAppSessionId
}

struct ClientAppTokensResponse: Codable, Hashable, Sendable {
    let accessToken: String
    let refreshToken: String
}

struct ClientAppVisitSchema: Codable, Hashable, Sendable {
    let sessionId: SessionId
    let date: LocalDate
    let startTime: LocalTime
    var groupName: String?
    let presence: AttendancePresence
}

extension ClientAppVisitSchema {
    enum CodingKeys: String, CodingKey {
        case sessionId
        case date
        case startTime
        case groupName
        case presence
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        sessionId = try container.decode(SessionId.self, forKey: .sessionId)
        date = try container.decode(LocalDate.self, forKey: .date)
        startTime = try container.decode(LocalTime.self, forKey: .startTime)
        groupName = try container.decodeIfPresent(String.self, forKey: .groupName)
        presence = try container.decode(AttendancePresence.self, forKey: .presence)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(sessionId, forKey: .sessionId)
        try container.encode(date, forKey: .date)
        try container.encode(startTime, forKey: .startTime)
        try container.encode(groupName, forKey: .groupName)
        try container.encode(presence, forKey: .presence)
    }
}

struct ClientAppVisitsResponse: Codable, Hashable, Sendable {
    let monthStart: LocalDate
    let visits: [ClientAppVisitSchema]
    let presentCount: Int
    let planned: [LocalDate]
    let today: LocalDate
}

struct ClientId: Codable, Hashable, Sendable {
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

enum Currency: String, Codable, Hashable, Sendable {
    case rub = "RUB"
    case usd = "USD"
    case eur = "EUR"
    case kzt = "KZT"
    case byn = "BYN"
    case uah = "UAH"
}

enum DevicePlatform: String, Codable, Hashable, Sendable {
    case macos = "MACOS"
    case windows = "WINDOWS"
    case linux = "LINUX"
    case ios = "IOS"
    case android = "ANDROID"
    case other = "OTHER"
}

enum EndingSoonReason: String, Codable, Hashable, Sendable {
    case byDate = "BY_DATE"
    case bySessions = "BY_SESSIONS"
}

enum LedgerKind: String, Codable, Hashable, Sendable {
    case sale = "SALE"
    case saleReturn = "SALE_RETURN"
    case payment = "PAYMENT"
    case payout = "PAYOUT"
    case adjustment = "ADJUSTMENT"
    case income = "INCOME"
    case expense = "EXPENSE"
    case transfer = "TRANSFER"
    case opening = "OPENING"
    case reversal = "REVERSAL"
}

struct LedgerTransactionId: Codable, Hashable, Sendable {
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

struct MedicalCertificateSchema: Codable, Hashable, Sendable {
    let state: MedicalCertificateStateSchema
    var document: UploadResponse? = nil
    var pendingDocument: UploadResponse? = nil
}

extension MedicalCertificateSchema {
    enum CodingKeys: String, CodingKey {
        case state
        case document
        case pendingDocument
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        state = try container.decode(MedicalCertificateStateSchema.self, forKey: .state)
        document = try container.decodeIfPresent(UploadResponse.self, forKey: .document)
        pendingDocument = try container.decodeIfPresent(UploadResponse.self, forKey: .pendingDocument)
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(state, forKey: .state)
        try container.encodeIfPresent(document, forKey: .document)
        try container.encodeIfPresent(pendingDocument, forKey: .pendingDocument)
    }
}

enum MedicalCertificateStateSchema: Codable, Hashable, Sendable {
    case expired(MedicalCertificateStateSchemaExpired)
    case missing(MedicalCertificateStateSchemaMissing)
    case valid(MedicalCertificateStateSchemaValid)

    private enum Discriminator: String, CodingKey {
        case type = "type"
    }

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Discriminator.self)
        let tag = try container.decode(String.self, forKey: .type)
        switch tag {
        case "expired": self = .expired(try MedicalCertificateStateSchemaExpired(from: decoder))
        case "missing": self = .missing(try MedicalCertificateStateSchemaMissing(from: decoder))
        case "valid": self = .valid(try MedicalCertificateStateSchemaValid(from: decoder))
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
        case .valid(let value):
            try container.encode("valid", forKey: .type)
            try value.encode(to: encoder)
        }
    }
}

struct MedicalCertificateStateSchemaExpired: Codable, Hashable, Sendable {
    let until: LocalDate
}

struct MedicalCertificateStateSchemaMissing: Codable, Hashable, Sendable {
}

struct MedicalCertificateStateSchemaValid: Codable, Hashable, Sendable {
    let until: LocalDate
    let expiringSoon: Bool
}

struct MembershipId: Codable, Hashable, Sendable {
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

struct Money: Codable, Hashable, Sendable {
    let minorUnits: Int64
    let currency: Currency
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

struct SessionId: Codable, Hashable, Sendable {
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

enum SessionStatus: String, Codable, Hashable, Sendable {
    case scheduled = "SCHEDULED"
    case completed = "COMPLETED"
    case cancelled = "CANCELLED"
}

struct UploadId: Codable, Hashable, Sendable {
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

struct UploadResponse: Codable, Hashable, Sendable {
    let id: UploadId
    let url: String
    let originalName: String
    let contentType: String
    let sizeBytes: Int64
}
