import SwiftUI

/// Раздел «Абонемент и оплата» профиля [profile] через [api]: баланс или долг, абонементы — текущие и прошлые
/// со списаниями — и история движений баланса. Кнопок оплаты и продления нет. Порт `payments/Payments.tsx` веба.
struct PaymentsView: View {
    let api: any CabinetApi
    let profile: ClientAppProfileSchema
    @State private var balance = Loaded<ClientAppBalanceResponse>.loading
    @State private var memberships = Loaded<ClientAppMembershipsResponse>.loading
    @State private var balanceAttempt = 0
    @State private var membershipsAttempt = 0

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                LoadedView(state: balance, retry: { balanceAttempt += 1 }) { BalanceCard(balance: $0) }
                LoadedView(state: memberships, retry: { membershipsAttempt += 1 }) {
                    MembershipList(memberships: $0.memberships)
                }
                if case .ready(let value) = balance {
                    BalanceHistory(entries: value.entries)
                }
            }
            .padding(16)
        }
        .background(Palette.background)
        .navigationTitle(tr("payments.title"))
        .refreshable {
            async let balance: Void = loadBalance()
            async let memberships: Void = loadMemberships()
            _ = await (balance, memberships)
        }
        .task(id: Load(profile: profile, attempt: balanceAttempt)) {
            balance = .loading
            await loadBalance()
        }
        .task(id: Load(profile: profile, attempt: membershipsAttempt)) {
            memberships = .loading
            await loadMemberships()
        }
    }

    /// Загружает баланс; отменённая загрузка состояние не трогает.
    private func loadBalance() async {
        let loaded = Loaded(await api.balance(orgId: profile.orgId, clientId: profile.clientId))
        if !Task.isCancelled {
            balance = loaded
        }
    }

    /// Загружает абонементы; отменённая загрузка состояние не трогает.
    private func loadMemberships() async {
        let loaded = Loaded(await api.memberships(orgId: profile.orgId, clientId: profile.clientId))
        if !Task.isCancelled {
            memberships = loaded
        }
    }

    /// Ключ загрузки: смена профиля или повтор запускают запрос заново.
    private struct Load: Equatable {
        let profile: ClientAppProfileSchema
        let attempt: Int
    }
}

extension Loaded {
    /// Состояние по ответу [result]: данные или текст ошибки.
    init(_ result: ApiResult<T>) {
        switch result {
        case .success(let value): self = .ready(value)
        case .failure(let error): self = .failed(message: error.text)
        }
    }
}

/// Карточка баланса: сумма или долг красным, неоплаченные занятия с подсказкой.
private struct BalanceCard: View {
    let balance: ClientAppBalanceResponse

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(tr("balance.title")).font(.headline).foregroundStyle(Palette.muted)
                Spacer()
                if balance.inDebt {
                    Tag(text: tr("balance.debt"), color: Palette.danger, background: Palette.dangerSoft)
                }
            }
            Text(balance.balance.formatted())
                .font(.system(size: 34, weight: .heavy))
                .foregroundStyle(balance.inDebt ? Palette.danger : Palette.text)
            if balance.unpaidSessions > 0 {
                Text(tr("balance.unpaid", balance.unpaidSessions) + ". " + tr("balance.unpaidHint"))
                    .foregroundStyle(Palette.muted)
            }
        }
        .card()
    }
}

/// Абонементы [memberships]: текущие карточками, затем прошлые; без абонементов вовсе ничего не показывается.
private struct MembershipList: View {
    let memberships: [ClientAppMembershipSchema]

    var body: some View {
        if !memberships.isEmpty {
            let current = memberships.filter(\.isCurrent)
            let past = memberships.filter { !$0.isCurrent }
            if current.isEmpty {
                Text(tr("memberships.none")).foregroundStyle(Palette.muted).card()
            }
            ForEach(current, id: \.id) { MembershipCard(membership: $0) }
            if !past.isEmpty {
                SectionTitle(text: tr("memberships.past"))
                ForEach(past, id: \.id) { MembershipCard(membership: $0) }
            }
        }
    }
}

/// Карточка абонемента [membership]: название, «Заканчивается», полоса остатка, строки состояния
/// и раскрываемые списания.
private struct MembershipCard: View {
    let membership: ClientAppMembershipSchema

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Text(membership.name).font(.headline).foregroundStyle(Palette.text)
                Spacer()
                if !membership.endingSoon.isEmpty {
                    Tag(
                        text: tr("memberships.endingSoon"), color: Palette.warningText,
                        background: Palette.warningSoft)
                }
            }
            if let share = membership.remainingShare {
                ProgressView(value: share)
                    .tint(Palette.accent)
                    .accessibilityHidden(true)
            }
            ForEach(membership.details(), id: \.self) {
                Text($0).font(.subheadline).foregroundStyle(Palette.muted)
            }
            DisclosureGroup(tr("memberships.debits", membership.debits.count)) {
                VStack(alignment: .leading, spacing: 6) {
                    if membership.debits.isEmpty {
                        Text(tr("memberships.noDebits")).foregroundStyle(Palette.muted)
                    }
                    ForEach(membership.debits, id: \.sessionId) { debit in
                        HStack {
                            Text(debit.sessionDate.formatted("dMMMM"))
                            Spacer()
                            if let group = debit.groupName {
                                Text(group).foregroundStyle(Palette.muted)
                            }
                        }
                        .font(.subheadline)
                        .accessibilityElement(children: .combine)
                    }
                }
                .padding(.top, 8)
            }
            .tint(Palette.accent)
        }
        .card()
    }
}

/// История движений баланса [entries] с типом операции и датой.
private struct BalanceHistory: View {
    let entries: [ClientAppBalanceEntrySchema]

    var body: some View {
        SectionTitle(text: tr("balance.history"))
        if entries.isEmpty {
            Text(tr("balance.empty")).foregroundStyle(Palette.muted).card()
        } else {
            VStack(spacing: 0) {
                ForEach(entries, id: \.id) { entry in
                    HStack {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(tr(entry.kindKey)).foregroundStyle(Palette.text)
                            Text(entry.occurredOn.formatted("dMMMMy"))
                                .font(.subheadline)
                                .foregroundStyle(Palette.muted)
                        }
                        Spacer()
                        Text(entry.amount.formatted(signed: true))
                            .bold()
                            .foregroundStyle(entry.amount.minorUnits > 0 ? Palette.accent : Palette.text)
                    }
                    .padding(.vertical, 12)
                    .accessibilityElement(children: .combine)
                    if entry.id != entries.last?.id {
                        Divider().overlay(Palette.line)
                    }
                }
            }
            .card()
        }
    }
}

/// Заголовок группы карточек.
private struct SectionTitle: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.title3.bold())
            .foregroundStyle(Palette.text)
            .padding(.top, 8)
            .accessibilityAddTraits(.isHeader)
    }
}
