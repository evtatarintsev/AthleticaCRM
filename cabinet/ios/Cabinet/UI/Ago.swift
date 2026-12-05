import Foundation

/// Сколько прошло от [instant] до [now] на языке [locale] в поясе [timeZone]: «сейчас», «2 минуты назад»,
/// «вчера»; старше недели — дата. Порт `ui/ago.ts` веба.
func ago(_ instant: Date, now: Date, locale: Locale = .current, timeZone: TimeZone = .current) -> String {
    let seconds = max(0, Int(now.timeIntervalSince(instant).rounded(.down)))
    let relative = RelativeDateTimeFormatter()
    relative.locale = locale
    relative.dateTimeStyle = .named
    relative.unitsStyle = .full
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = timeZone
    relative.calendar = calendar
    let components: DateComponents
    switch seconds {
    case ..<60:
        components = DateComponents(second: 0)
    case ..<3_600:
        components = DateComponents(minute: -(seconds / 60))
    case ..<86_400:
        components = DateComponents(hour: -(seconds / 3_600))
    case ..<604_800:
        components = DateComponents(day: -(seconds / 86_400))
    default:
        var style = Date.FormatStyle(date: .abbreviated, time: .omitted)
        style.locale = locale
        style.timeZone = timeZone
        return instant.formatted(style)
    }
    return relative.localizedString(from: components)
}
