import Foundation
import Testing

@testable import Cabinet

/// Тело ответа расписания: неделя с понедельника [weekStart] и одно занятие на [date]; [notified] — «Не придём».
private func week(_ weekStart: String, date: String = "2026-11-20", notified: Bool = false) -> String {
    """
    {"weekStart":"\(weekStart)","today":"2026-11-20","next":null,"sessions":[{
    "sessionId":"0190a000-0000-7000-8000-000000000010","date":"\(date)","startTime":"18:00","endTime":"19:30",
    "groupName":"Футбол","hallName":"Зал","coaches":["Пётр"],"status":"SCHEDULED","movedFrom":null,
    "hasStarted":false,"absenceNoticeAt":\(notified ? "\"2026-11-18T09:15:30Z\"" : "null")}]}
    """
}

let testProfile = ClientAppProfileSchema(
    orgId: OrgId("0190a000-0000-7000-8000-000000000001"), orgName: "Клуб",
    clientId: ClientId("0190a000-0000-7000-8000-000000000002"), clientName: "Маша")

/// Параметр [name] запроса [request].
private func query(_ request: URLRequest, _ name: String) -> String? {
    URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == name }?.value
}

/// Модель расписания на подменном транспорте и календарная логика недели.
@MainActor
struct ScheduleModelTests {
    @Test func arrowsShiftFromShownWeek() async {
        let transport = FakeTransport(queue: [(200, week("2026-11-16"))])
        let model = ScheduleModel(api: testApi(transport), profile: testProfile)
        await model.load()
        #expect(model.weekOf == nil)
        model.shift(weeks: 1)
        #expect(model.weekOf == LocalDate("2026-11-23"))
        model.shift(weeks: -2)
        #expect(model.weekOf == LocalDate("2026-11-09"))
        #expect(await query(transport.requests[0], "weekOf") == nil)
    }

    @Test func initialDateIsRequested() async {
        let transport = FakeTransport(queue: [(200, week("2026-12-28", date: "2026-12-30"))])
        let model = ScheduleModel(api: testApi(transport), profile: testProfile, weekOf: LocalDate("2026-12-30"))
        await model.load()
        #expect(await query(transport.requests[0], "weekOf") == "2026-12-30")
        model.shift(weeks: 1)
        #expect(model.weekOf == LocalDate("2027-01-06"))
    }

    @Test func arrowsWaitForLoadedWeek() {
        let model = ScheduleModel(api: testApi(FakeTransport(queue: [])), profile: testProfile)
        model.shift(weeks: 1)
        #expect(model.weekOf == nil)
    }

    @Test func notifyReloadsWeek() async throws {
        let transport = FakeTransport(queue: [
            (200, week("2026-11-16")), (204, ""), (200, week("2026-11-16", notified: true)),
        ])
        let model = ScheduleModel(api: testApi(transport), profile: testProfile)
        await model.load()
        guard case .ready(let before) = model.state else {
            Issue.record("нет недели")
            return
        }
        await model.notify(before.sessions[0])
        #expect(await transport.paths[1].hasSuffix("client-app/absence-notices/create"))
        let body = try #require(await transport.requests[1].httpBody)
        #expect(String(decoding: body, as: UTF8.self).contains("0190a000-0000-7000-8000-000000000010"))
        guard case .ready(let after) = model.state else {
            Issue.record("нет недели после «Не придём»")
            return
        }
        #expect(after.sessions[0].absenceNoticeAt != nil)
        #expect(!model.busy)
        #expect(model.error == nil)
    }

    @Test func cancelNoticeFailureKeepsWeek() async {
        let transport = FakeTransport(queue: [
            (200, week("2026-11-16", notified: true)),
            (400, #"{"code":"SESSION_STARTED","message":"Занятие уже началось"}"#),
        ])
        let model = ScheduleModel(api: testApi(transport), profile: testProfile)
        await model.load()
        guard case .ready(let before) = model.state else {
            Issue.record("нет недели")
            return
        }
        await model.cancelNotice(before.sessions[0])
        #expect(await transport.paths[1].hasSuffix("client-app/absence-notices/cancel"))
        #expect(model.error == "Занятие уже началось")
        #expect(!model.busy)
        guard case .ready(let after) = model.state else {
            Issue.record("неделя пропала")
            return
        }
        #expect(after == before)
    }
}

/// Календарь недели и подписи.
struct WeekTests {
    let ru = Locale(identifier: "ru")

    @Test func addingDaysCrossesMonthAndYear() {
        #expect(LocalDate("2026-11-30")!.adding(days: 1) == LocalDate("2026-12-01"))
        #expect(LocalDate("2026-12-28")!.adding(days: 7) == LocalDate("2027-01-04"))
        #expect(LocalDate("2026-03-02")!.adding(days: -7) == LocalDate("2026-02-23"))
    }

    @Test func dayTitles() {
        let today = LocalDate("2026-11-20")!
        #expect(dayTitle(LocalDate("2026-11-17")!, today: today, locale: ru) == "Вторник, 17 ноября")
        #expect(dayTitle(today, today: today, locale: ru).contains("20 ноября"))
        #expect(weekRange(LocalDate("2026-11-16")!, locale: ru) == "16 ноября – 22 ноября")
    }

    @Test func sessionsGroupedByDayInOrder() throws {
        let data = Data(week("2026-11-16").utf8)
        let one = try apiDecoder().decode(ClientAppScheduleResponse.self, from: data).sessions[0]
        let other = ClientAppScheduleSessionSchema(
            sessionId: SessionId(UUID().uuidString), date: LocalDate("2026-11-18")!,
            startTime: LocalTime(hour: 9, minute: 0),
            endTime: LocalTime(hour: 10, minute: 0), groupName: nil, hallName: "Зал", coaches: [],
            status: .cancelled, movedFrom: nil, hasStarted: false, absenceNoticeAt: nil)
        let days = sessionsByDay([one, other, one])
        #expect(days.map(\.date) == [LocalDate("2026-11-20"), LocalDate("2026-11-18")])
        #expect(days[0].sessions.count == 2)
        #expect(one.noticeOpen)
        #expect(!other.noticeOpen)
        #expect(one.place == "Зал · Пётр")
    }
}
