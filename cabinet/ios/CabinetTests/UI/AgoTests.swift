import Foundation
import Testing

@testable import Cabinet

/// Тесты `ago` — повторяют `ui/ago.test.ts` веба.
struct AgoTests {
    let now = Date(timeIntervalSince1970: 1_795_176_000)  // 2026-11-20T12:00:00Z
    let ru = Locale(identifier: "ru")
    let utc = TimeZone(identifier: "UTC")!

    /// Момент на [seconds] секунд раньше `now`.
    func before(_ seconds: Int) -> Date {
        now.addingTimeInterval(TimeInterval(-seconds))
    }

    @Test func recentIsRelative() {
        #expect(ago(before(10), now: now, locale: ru, timeZone: utc) == "сейчас")
        #expect(ago(before(120), now: now, locale: ru, timeZone: utc) == "2 минуты назад")
        #expect(ago(before(6 * 3_600), now: now, locale: ru, timeZone: utc) == "6 часов назад")
        #expect(ago(before(86_400), now: now, locale: ru, timeZone: utc) == "вчера")
    }

    @Test func olderThanWeekIsDate() {
        let date = ago(before(8 * 86_400), now: now, locale: ru, timeZone: utc)
        // Foundation разделяет части даты неразрывными пробелами, Intl веба — обычными
        #expect(date.replacing(/[\u{00A0}\u{202F}]/, with: " ") == "12 нояб. 2026 г.")
    }
}
