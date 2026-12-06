import Foundation
import Testing

@testable import Cabinet

/// Логика «Абонемент и оплата» и календаря посещений: как в `payments`/`memberships`/`balance`/`visits` веба.
struct PaymentsTests {
    private let ru = Locale(identifier: "ru_RU")

    /// Абонемент с состоянием [state] и признаком [ended]; прочие поля — по необходимости теста.
    private func membership(
        _ state: ClientAppMembershipState, ended: Bool = false, total: Int? = 8, left: Int? = 3,
        endDate: LocalDate? = nil, activateOn: LocalDate? = nil, closedOn: LocalDate? = nil,
        freeze: ClientAppMembershipFreezeSchema? = nil
    ) -> ClientAppMembershipSchema {
        ClientAppMembershipSchema(
            id: MembershipId("0190a000-0000-7000-8000-000000000001"), name: "8 занятий", state: state,
            sessionsTotal: total, sessionsRemaining: left, startDate: nil, endDate: endDate,
            activateOn: activateOn, endingSoon: [], ended: ended, freeze: freeze, closedOn: closedOn, debits: [])
    }

    @Test("текущие: действующий не закончившийся и ждущий активации") func current() {
        #expect(membership(.active).isCurrent)
        #expect(membership(.inactive).isCurrent)
        #expect(!membership(.active, ended: true).isCurrent)
        #expect(!membership(.closed).isCurrent)
        #expect(!membership(.revoked).isCurrent)
    }

    @Test("полоса остатка: доля, у безлимита и пустого — нет") func share() {
        #expect(membership(.active, total: 8, left: 2).remainingShare == 0.25)
        #expect(membership(.active, total: nil, left: nil).remainingShare == nil)
        #expect(membership(.active, total: 0, left: 0).remainingShare == nil)
    }

    @Test("строки состояния: остаток со сроком, заморозка, активация, закрытие") func details() {
        let dec = LocalDate(year: 2026, month: 12, day: 31)
        let until = tr("memberships.until", dec.formatted("dMMMM", locale: ru))
        #expect(
            membership(.active, endDate: dec).details(locale: ru) == [tr("memberships.left", 3, 8) + ", " + until])
        #expect(
            membership(.active, ended: true, total: nil, endDate: dec).details(locale: ru)
                == [tr("memberships.unlimited"), tr("memberships.ended")])
        #expect(membership(.inactive).details(locale: ru).last == tr("memberships.startsOnVisit"))
        #expect(
            membership(.inactive, activateOn: dec).details(locale: ru).last
                == tr("memberships.startsOn", dec.formatted("dMMMM", locale: ru)))
        #expect(membership(.revoked).details(locale: ru).last == tr("memberships.revoked"))
        let frozen = membership(
            .active,
            freeze: ClientAppMembershipFreezeSchema(
                startDate: LocalDate(year: 2026, month: 12, day: 1), endDate: LocalDate(year: 2026, month: 12, day: 7)))
        #expect(frozen.details(locale: ru).count == 2)
    }

    @Test("корректировка по знаку суммы, прочие операции — по типу") func entryKind() {
        let entry = { (kind: LedgerKind, minor: Int64) in
            ClientAppBalanceEntrySchema(
                id: LedgerTransactionId("0190a000-0000-7000-8000-000000000002"),
                occurredOn: LocalDate(year: 2026, month: 12, day: 1), kind: kind,
                amount: Money(minorUnits: minor, currency: .rub))
        }
        #expect(entry(.adjustment, -100).kindKey == "balance.kind.debit")
        #expect(entry(.adjustment, 100).kindKey == "balance.kind.credit")
        #expect(entry(.saleReturn, 100).kindKey == "balance.kind.saleReturn")
    }

    @Test("дата без пояса не сдвигается западнее GMT") func dayFormat() {
        #expect(LocalDate(year: 2026, month: 12, day: 5).formatted("dMMMM", locale: ru) == "5 декабря")
    }

    @Test("сдвиг месяца через границу года") func monthShift() {
        let jan = LocalDate(year: 2026, month: 1, day: 20)
        #expect(jan.shiftingMonth(by: -1) == LocalDate(year: 2025, month: 12, day: 1))
        #expect(jan.shiftingMonth(by: 12) == LocalDate(year: 2027, month: 1, day: 1))
        #expect(
            LocalDate(year: 2026, month: 12, day: 1).shiftingMonth(by: 1) == LocalDate(year: 2027, month: 1, day: 1))
    }

    @Test("дни недели с понедельника") func weekdays() {
        #expect(mondayFirstWeekdays(locale: ru).first?.lowercased() == "пн")
        #expect(mondayFirstWeekdays(locale: ru).count == 7)
    }
}
