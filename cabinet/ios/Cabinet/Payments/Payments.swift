import Foundation

extension LocalDate {
    /// День на языке [locale] по шаблону ICU [template] («dMMMM» — «5 декабря», «dMMMMy» — с годом,
    /// «LLLLy» — месяц с годом). Дата приходит без пояса, поэтому форматируется в GMT — иначе западнее
    /// GMT она сдвинулась бы на день.
    func formatted(_ template: String, locale: Locale = .current) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        let formatter = DateFormatter()
        formatter.calendar = calendar
        formatter.timeZone = .gmt
        formatter.locale = locale
        formatter.setLocalizedDateFormatFromTemplate(template)
        return formatter.string(from: calendar.date(from: components)!)
    }
}

extension ClientAppBalanceResponse {
    /// Баланс отрицательный — у клиента долг.
    var inDebt: Bool { balance.minorUnits < 0 }
}

extension ClientAppBalanceEntrySchema {
    /// Ключ словаря с типом операции понятными словами; корректировка — по знаку суммы.
    var kindKey: String {
        switch kind {
        case .sale: "balance.kind.sale"
        case .saleReturn: "balance.kind.saleReturn"
        case .payment: "balance.kind.payment"
        case .payout: "balance.kind.payout"
        case .adjustment: amount.minorUnits < 0 ? "balance.kind.debit" : "balance.kind.credit"
        case .income: "balance.kind.income"
        case .expense: "balance.kind.expense"
        case .transfer: "balance.kind.transfer"
        case .opening: "balance.kind.opening"
        case .reversal: "balance.kind.reversal"
        }
    }
}

extension ClientAppMembershipSchema {
    /// Абонемент действует или ждёт активации — показывается среди текущих, а не в прошлых. Закончившийся,
    /// но ещё не закрытый сотрудником активный абонемент для клиента уже прошлый.
    var isCurrent: Bool { (state == .active && !ended) || state == .inactive }

    /// Доля оставшихся занятий от 0 до 1 для полосы остатка; у безлимита — `nil`.
    var remainingShare: Double? {
        guard let total = sessionsTotal, let left = sessionsRemaining, total > 0 else {
            return nil
        }
        return min(1, max(0, Double(left) / Double(total)))
    }

    /// Строки под названием на языке [locale]: остаток и срок, заморозка, состояние — как `Details` веба.
    func details(locale: Locale = .current) -> [String] {
        let day = { (date: LocalDate) in date.formatted("dMMMM", locale: locale) }
        let live = state == .active && !ended
        var sessions =
            if let total = sessionsTotal, let left = sessionsRemaining {
                tr("memberships.left", left, total)
            } else {
                tr("memberships.unlimited")
            }
        if live, let endDate {
            sessions += ", " + tr("memberships.until", day(endDate))
        }
        var lines = [sessions]
        if let freeze {
            lines.append(tr("memberships.frozen", day(freeze.startDate), day(freeze.endDate)))
        }
        switch state {
        case .inactive:
            lines.append(activateOn.map { tr("memberships.startsOn", day($0)) } ?? tr("memberships.startsOnVisit"))
        case .active where ended:
            lines.append(tr("memberships.ended"))
        case .closed:
            if let closedOn {
                lines.append(tr("memberships.closedOn", day(closedOn)))
            }
        case .revoked:
            lines.append(tr("memberships.revoked"))
        case .active:
            break
        }
        return lines
    }
}
