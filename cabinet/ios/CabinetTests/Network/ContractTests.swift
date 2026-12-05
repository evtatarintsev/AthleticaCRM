import Foundation
import Testing

@testable import Cabinet

/// Разбор ответов сервера сгенерированным контрактом: фикстуры — JSON в том виде, как его отдаёт сервер.
struct ContractTests {
    let org = OrgId("0190a000-0000-7000-8000-000000000001")
    let client = ClientId("0190a000-0000-7000-8000-000000000002")

    /// Значение ответа [call] на фикстуру [name] из `CabinetTests/Fixtures`.
    func decoded<T>(_ name: String, _ call: (any CabinetApi) async -> ApiResult<T>) async throws -> T {
        let url = try #require(Bundle(for: FixtureBundle.self).url(forResource: name, withExtension: "json"))
        let body = try String(contentsOf: url, encoding: .utf8)
        switch await call(testApi(FakeTransport(queue: [(200, body)]))) {
        case .success(let value):
            return value
        case .failure(let error):
            throw error
        }
    }

    @Test func profiles() async throws {
        let profiles = try await decoded("profiles") { await $0.profiles() }

        #expect(profiles.profiles.count == 2)
        #expect(profiles.profiles[0].orgId == org)
        #expect(profiles.profiles[1].clientName == "Маша Иванова")
        #expect(profiles.newInvitations == 1)
    }

    @Test func `расписание с новым полем сервера`() async throws {
        let schedule = try await decoded("schedule") { await $0.schedule(orgId: org, clientId: client, weekOf: nil) }

        let session = try #require(schedule.sessions.first)
        #expect(schedule.sessions.count == 1)
        #expect(schedule.weekStart == LocalDate(year: 2026, month: 11, day: 16))
        #expect(session.startTime == LocalTime(hour: 18, minute: 0))
        #expect(
            session.movedFrom
                == ClientAppMovedFromSchema(
                    date: LocalDate(year: 2026, month: 11, day: 19), startTime: LocalTime(hour: 17, minute: 0)))
        #expect(session.absenceNoticeAt == utc("2026-11-18T09:15:30.123456Z"))
        #expect(schedule.next == nil)
    }

    @Test func balance() async throws {
        let balance = try await decoded("balance") { await $0.balance(orgId: org, clientId: client) }

        #expect(balance.balance == Money(minorUnits: -120_050, currency: .rub))
        #expect(balance.entries.map(\.kind) == [.payment, .adjustment])
    }

    @Test func `сеансы — время с долями секунды и без`() async throws {
        let sessions = try await decoded("sessions") { await $0.sessions() }

        #expect(sessions.sessions.map(\.createdAt) == [utc("2026-12-04T10:15:30.123Z"), utc("2026-12-04T10:15:30Z")])
        #expect(sessions.sessions[0].platform == .ios)
        #expect(sessions.sessions[1].ip == nil)
    }

    /// Момент времени из ISO 8601 [text].
    func utc(_ text: String) -> Date? {
        let style = Date.ISO8601FormatStyle(includingFractionalSeconds: text.contains("."))
        return try? style.parse(text)
    }
}

/// Класс-метка тестового бандла с фикстурами.
private final class FixtureBundle {}
