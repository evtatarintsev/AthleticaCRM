import Foundation
import Testing

@testable import Cabinet

/// Разбор и печать `LocalDate` и `LocalTime` из `ApiSupport.swift` в формате сервера.
struct LocalDateTimeTests {
    @Test func dateRoundTrip() {
        #expect(LocalDate("2026-02-03")?.description == "2026-02-03")
        #expect(LocalDate("2026-2-3") == nil)
        #expect(LocalDate("2026-13-01") == nil)
        #expect(LocalDate(year: 2026, month: 1, day: 31) < LocalDate(year: 2026, month: 2, day: 1))
    }

    @Test func timeAsKotlinxPrintsIt() {
        #expect(LocalTime("10:00")?.description == "10:00")
        #expect(LocalTime("10:00:30.5")?.description == "10:00:30")
        #expect(LocalTime("25:00") == nil)
    }
}
