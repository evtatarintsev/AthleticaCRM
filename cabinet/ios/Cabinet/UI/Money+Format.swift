import Foundation

extension Currency {
    /// Символ валюты для показа суммы.
    var symbol: String {
        switch self {
        case .rub: "₽"
        case .usd: "$"
        case .eur: "€"
        case .kzt: "₸"
        case .byn: "Br"
        case .uah: "₴"
        }
    }
}

extension Money {
    /// Сумма для показа на языке [locale] с символом валюты, как `ui/money.ts` веба: «-1 200,50 ₽» по-русски
    /// и «-$1,200.50» по-английски; [signed] — со знаком «+» у положительной суммы.
    func formatted(locale: Locale = .current, signed: Bool = false) -> String {
        let nbsp = "\u{00A0}"
        let english = locale.language.languageCode == .english
        let minor = minorUnits.magnitude
        let digits = Array(String(minor / 100))
        let groups = stride(from: digits.count, to: 0, by: -3).reversed().map {
            String(digits[max(0, $0 - 3)..<$0])
        }
        let fraction = String(format: "%02d", Int(minor % 100))
        let amount = groups.joined(separator: english ? "," : nbsp) + (english ? "." : ",") + fraction
        let sign = minorUnits < 0 ? "-" : signed && minorUnits > 0 ? "+" : ""
        return english ? "\(sign)\(currency.symbol)\(amount)" : "\(sign)\(amount)\(nbsp)\(currency.symbol)"
    }
}
