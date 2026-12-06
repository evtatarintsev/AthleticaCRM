import Foundation

/// Календарь дат без пояса: дни считаются в UTC, чтобы пояс устройства не сдвигал день.
private let utcCalendar: Calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .gmt
    return calendar
}()

/// Локаль интерфейса: язык, на котором показаны строки приложения, а не регион устройства.
let uiLocale = Locale(identifier: Bundle.main.preferredLocalizations.first ?? "ru")

extension LocalDate {
    /// Полночь даты в UTC — для форматирования.
    var utcDate: Date { utcCalendar.date(from: components)! }

    /// Дата, сдвинутая на [days] дней.
    func adding(days: Int) -> LocalDate {
        let shifted = utcCalendar.date(byAdding: .day, value: days, to: utcDate)!
        let parts = utcCalendar.dateComponents([.year, .month, .day], from: shifted)
        return LocalDate(year: parts.year!, month: parts.month!, day: parts.day!)
    }

    /// Число и месяц словами на языке [locale]: «20 ноября».
    func dayMonth(locale: Locale = uiLocale) -> String {
        format("dMMMM", locale: locale)
    }

    /// Дата по шаблону [template] (`DateFormatter.setLocalizedDateFormatFromTemplate`) на языке [locale].
    func format(_ template: String, locale: Locale) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = .gmt
        formatter.setLocalizedDateFormatFromTemplate(template)
        return formatter.string(from: utcDate)
    }
}

extension LocalTime {
    /// Время без секунд: `10:00`.
    var hhmm: String { String(format: "%02d:%02d", hour, minute) }
}

/// Заголовок дня [date]: «Сегодня, 20 ноября» для [today], иначе «Вторник, 17 ноября».
func dayTitle(_ date: LocalDate, today: LocalDate, locale: Locale = uiLocale) -> String {
    let dayMonth = date.dayMonth(locale: locale)
    if date == today {
        return tr("schedule.today", dayMonth)
    }
    let weekday = date.format("EEEE", locale: locale)
    return weekday.prefix(1).uppercased(with: locale) + weekday.dropFirst() + ", " + dayMonth
}

/// Подпись недели с понедельника [weekStart]: «16 ноября – 22 ноября».
func weekRange(_ weekStart: LocalDate, locale: Locale = uiLocale) -> String {
    "\(weekStart.dayMonth(locale: locale)) – \(weekStart.adding(days: 6).dayMonth(locale: locale))"
}

extension ClientAppScheduleSessionSchema {
    /// Зал и тренеры одной строкой.
    var place: String { ([hallName] + coaches).joined(separator: " · ") }

    /// Можно предупредить «Не придём» или отменить предупреждение: занятие запланировано и не началось.
    var noticeOpen: Bool { status == .scheduled && !hasStarted }

    /// Откуда перенесено: время, если день тот же, иначе день и время; `nil` — не переносилось.
    func movedFromText(today: LocalDate, locale: Locale = uiLocale) -> String? {
        movedFrom.map {
            $0.date == date
                ? $0.startTime.hhmm : "\(dayTitle($0.date, today: today, locale: locale)), \($0.startTime.hhmm)"
        }
    }
}

/// Занятия [sessions] по дням в порядке появления дней в ответе.
func sessionsByDay(_ sessions: [ClientAppScheduleSessionSchema]) -> [(
    date: LocalDate, sessions: [ClientAppScheduleSessionSchema]
)] {
    var days: [LocalDate] = []
    sessions.forEach { if !days.contains($0.date) { days.append($0.date) } }
    return days.map { day in (day, sessions.filter { $0.date == day }) }
}
