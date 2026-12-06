import Foundation

/// День календаря посещений: был, не был, сегодня, занятие впереди или обычный день.
enum DayState: Hashable, Sendable {
    case was
    case miss
    case today
    case plan
    case none
}

/// Число месяца с состоянием.
struct CalendarDay: Hashable, Sendable {
    /// Число месяца.
    let day: Int
    /// Состояние дня.
    let state: DayState
}

/// Клетки календаря месяца [month] с понедельника: `nil` — пустые клетки перед первым числом, дальше дни
/// с состоянием. «Был» важнее «не был», отметка — важнее «сегодня», «сегодня» — важнее «впереди».
/// Порт `visits/calendar.ts` веба.
func monthCells(_ month: ClientAppVisitsResponse) -> [CalendarDay?] {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .gmt
    let start = LocalDate(year: month.monthStart.year, month: month.monthStart.month, day: 1)
    let first = calendar.date(from: start.components)!
    let length = calendar.range(of: .day, in: .month, for: first)!.count
    let offset = (calendar.component(.weekday, from: first) + 5) % 7
    let marked = { (date: LocalDate, presence: AttendancePresence) in
        month.visits.contains { $0.date == date && $0.presence == presence }
    }
    let state = { (date: LocalDate) -> DayState in
        if marked(date, .present) {
            return .was
        }
        if marked(date, .absent) {
            return .miss
        }
        if date == month.today {
            return .today
        }
        return month.planned.contains(date) ? .plan : .none
    }
    let days = (1...length).map {
        CalendarDay(day: $0, state: state(LocalDate(year: start.year, month: start.month, day: $0)))
    }
    return Array(repeating: nil, count: offset) + days
}
