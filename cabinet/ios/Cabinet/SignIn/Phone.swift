import Foundation

/// Цифры номера [raw] по правилу сервера: российский номер из 11 цифр с ведущей `8` — с ведущей `7`.
func phoneDigits(_ raw: String) -> String {
    let digits = raw.filter(\.isASCIIDigit)
    return digits.count == 11 && digits.hasPrefix("8") ? "7" + digits.dropFirst() : digits
}

/// Номер из цифр [digits] с кодом страны для показа: «+7 800 500-82-75»; другой формат — «+» и цифры.
func formatPhone(_ digits: String) -> String {
    let chars = Array(digits)
    guard chars.count == 11, chars[0] == "7", digits.allSatisfy(\.isASCIIDigit) else {
        return "+" + digits
    }
    let part = { (from: Int, to: Int) in String(chars[from..<to]) }
    return "+7 \(part(1, 4)) \(part(4, 7))-\(part(7, 9))-\(part(9, 11))"
}

/// Время «м:сс» из [seconds].
func duration(_ seconds: Int64) -> String {
    "\(seconds / 60):" + String(format: "%02d", Int(seconds % 60))
}

extension Character {
    /// Цифра 0–9 (а не любая цифра Юникода).
    fileprivate var isASCIIDigit: Bool { ("0"..."9").contains(self) }
}
