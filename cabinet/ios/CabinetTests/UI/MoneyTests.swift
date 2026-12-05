import Foundation
import Testing

@testable import Cabinet

/// Повторяет `ui/money.test.ts` веба.
struct MoneyTests {
    @Test("рубли с копейками и знаком") func rubles() {
        let ru = Locale(identifier: "ru")
        #expect(Money(minorUnits: 50_000, currency: .rub).formatted(locale: ru, signed: true) == "+500,00\u{00A0}₽")
        #expect(Money(minorUnits: -120_050, currency: .rub).formatted(locale: ru) == "-1\u{00A0}200,50\u{00A0}₽")
    }

    @Test("английский с разделителем разрядов") func english() {
        let en = Locale(identifier: "en")
        #expect(Money(minorUnits: -123_456_789, currency: .usd).formatted(locale: en) == "-$1,234,567.89")
        #expect(Money(minorUnits: 5, currency: .eur).formatted(locale: en, signed: true) == "+€0.05")
    }
}
