import Testing

@testable import Cabinet

/// Повторяет `visits/calendar.test.ts` веба.
struct CalendarTests {
    /// Ноябрь 2026 (начинается в воскресенье): был 3-го, не был 13-го, сегодня 20-е, впереди 20-е и 24-е.
    private let november = ClientAppVisitsResponse(
        monthStart: LocalDate(year: 2026, month: 11, day: 1),
        visits: [
            ClientAppVisitSchema(
                sessionId: SessionId("0190a000-0000-7000-8000-000000000010"),
                date: LocalDate(year: 2026, month: 11, day: 3),
                startTime: LocalTime(hour: 18, minute: 0),
                groupName: "Футбол",
                presence: .present
            ),
            ClientAppVisitSchema(
                sessionId: SessionId("0190a000-0000-7000-8000-000000000011"),
                date: LocalDate(year: 2026, month: 11, day: 13),
                startTime: LocalTime(hour: 18, minute: 0),
                groupName: "Футбол",
                presence: .absent
            ),
        ],
        presentCount: 1,
        planned: [LocalDate(year: 2026, month: 11, day: 20), LocalDate(year: 2026, month: 11, day: 24)],
        today: LocalDate(year: 2026, month: 11, day: 20)
    )

    @Test("месяц с понедельника: пустые клетки и все дни") func monthFromMonday() {
        let cells = monthCells(november)
        #expect(cells.prefix(6).allSatisfy { $0 == nil })
        #expect(cells[6] == CalendarDay(day: 1, state: .none))
        #expect(cells.count == 6 + 30)
    }

    @Test("был, не был, сегодня важнее «впереди», впереди") func dayStates() {
        let states = Dictionary(uniqueKeysWithValues: monthCells(november).compactMap { $0 }.map { ($0.day, $0.state) })
        #expect(
            [states[3], states[13], states[20], states[24], states[25]] == [.was, .miss, .today, .plan, DayState.none])
    }
}
