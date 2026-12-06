import SwiftUI

extension LocalDate {
    /// Первое число месяца, сдвинутого от этой даты на [months].
    func shiftingMonth(by months: Int) -> LocalDate {
        let index = year * 12 + (month - 1) + months
        return LocalDate(year: index / 12, month: index % 12 + 1, day: 1)
    }
}

/// Названия дней недели с понедельника на языке [locale] — заголовки столбцов календаря.
func mondayFirstWeekdays(locale: Locale = .current) -> [String] {
    var calendar = Calendar(identifier: .gregorian)
    calendar.locale = locale
    let symbols = calendar.shortStandaloneWeekdaySymbols
    return Array(symbols[1...] + symbols[..<1])
}

/// Календарь посещений профиля [profile] через [api]: месяц со стрелками, сводка «N из M» и дни — был,
/// не был, сегодня, занятие впереди. Открывается из «Ещё» в `NavigationStack`, «Назад» — системный.
/// Порт `visits/Visits.tsx` веба.
struct VisitsView: View {
    let api: any CabinetApi
    let profile: ClientAppProfileSchema
    @State private var monthOf: LocalDate?
    @State private var state = Loaded<ClientAppVisitsResponse>.loading
    @State private var attempt = 0

    var body: some View {
        ScrollView {
            LoadedView(state: state, retry: { attempt += 1 }) { month in
                MonthCard(month: month) { monthOf = (monthOf ?? month.monthStart).shiftingMonth(by: $0) }
            }
            .padding(16)
        }
        .background(Palette.background)
        .navigationTitle(tr("visits.title"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: Load(profile: profile, monthOf: monthOf, attempt: attempt)) {
            state = .loading
            let loaded = Loaded(await api.visits(orgId: profile.orgId, clientId: profile.clientId, monthOf: monthOf))
            if !Task.isCancelled {
                state = loaded
            }
        }
    }

    /// Ключ загрузки: смена профиля, месяца или повтор запускают запрос заново.
    private struct Load: Equatable {
        let profile: ClientAppProfileSchema
        let monthOf: LocalDate?
        let attempt: Int
    }
}

/// Карточка месяца [month]: стрелки [shift] (−1 / +1 месяц), сводка, сетка дней и легенда.
private struct MonthCard: View {
    let month: ClientAppVisitsResponse
    let shift: (Int) -> Void
    private let columns = Array(repeating: GridItem(.flexible(), spacing: 0), count: 7)

    var body: some View {
        VStack(spacing: 16) {
            HStack {
                arrow(Icons.previous, label: tr("visits.previous"), by: -1)
                Spacer()
                Text(month.monthStart.formatted("LLLLy").capitalized(with: .current))
                    .font(.headline)
                    .foregroundStyle(Palette.text)
                Spacer()
                arrow(Icons.next, label: tr("visits.following"), by: 1)
            }
            Text(
                month.visits.isEmpty
                    ? tr("visits.empty") : tr("visits.summary", month.presentCount, month.visits.count)
            )
            .font(month.visits.isEmpty ? .body : .system(size: 28, weight: .heavy))
            .foregroundStyle(month.visits.isEmpty ? Palette.muted : Palette.text)
            .frame(maxWidth: .infinity, alignment: .leading)
            LazyVGrid(columns: columns, spacing: 6) {
                ForEach(mondayFirstWeekdays(), id: \.self) {
                    Text($0).font(.caption.bold()).foregroundStyle(Palette.muted)
                }
                .accessibilityHidden(true)
                ForEach(Array(monthCells(month).enumerated()), id: \.offset) { _, cell in
                    if let cell {
                        DayCell(day: cell)
                    } else {
                        Color.clear.frame(height: 38).accessibilityHidden(true)
                    }
                }
            }
            HStack(spacing: 16) {
                legend(Circle().fill(Palette.accent), tr("visits.present"))
                legend(Circle().fill(Palette.dangerSoft), tr("visits.absent"))
                legend(Circle().strokeBorder(planBorder, style: planStroke), tr("visits.planned"))
                Spacer()
            }
            .accessibilityHidden(true)
        }
        .card()
    }

    /// Круглая кнопка со стрелкой [icon] и подписью [label], сдвигающая месяц на [months].
    private func arrow(_ icon: String, label: String, by months: Int) -> some View {
        Button {
            shift(months)
        } label: {
            Image(systemName: icon)
                .frame(width: 44, height: 44)
                .background(Palette.accentSoft, in: Circle())
                .foregroundStyle(Palette.accentDark)
        }
        .accessibilityLabel(label)
    }

    /// Пункт легенды: кружок [mark] и подпись [text].
    private func legend(_ mark: some View, _ text: String) -> some View {
        HStack(spacing: 6) {
            mark.frame(width: 12, height: 12)
            Text(text).font(.caption.weight(.semibold)).foregroundStyle(Palette.muted)
        }
    }
}

/// Пунктирная рамка дня с занятием впереди.
private let planBorder = Color(hex: 0x8CC7D6)
private let planStroke = StrokeStyle(lineWidth: 2, dash: [4, 3])

/// Клетка дня [day]: кружок по состоянию дня и подпись состояния для VoiceOver.
private struct DayCell: View {
    let day: CalendarDay

    var body: some View {
        Text("\(day.day)")
            .font(.subheadline.weight(weight))
            .foregroundStyle(foreground)
            .frame(width: 38, height: 38)
            .background { background }
            .accessibilityLabel(label.map { "\(day.day), \($0)" } ?? "\(day.day)")
    }

    private var weight: Font.Weight {
        switch day.state {
        case .was, .miss: .bold
        case .today: .heavy
        case .plan: .semibold
        case .none: .regular
        }
    }

    private var foreground: Color {
        switch day.state {
        case .was: .white
        case .miss: Palette.danger
        case .today: Palette.accentDark
        case .plan, .none: Palette.text
        }
    }

    @ViewBuilder private var background: some View {
        switch day.state {
        case .was: Circle().fill(Palette.accentGradient)
        case .miss: Circle().fill(Palette.dangerSoft)
        case .today: Circle().strokeBorder(Palette.accent, lineWidth: 2)
        case .plan: Circle().strokeBorder(planBorder, style: planStroke)
        case .none: EmptyView()
        }
    }

    /// Подпись состояния дня для экранного диктора; у обычного дня её нет.
    private var label: String? {
        switch day.state {
        case .was: tr("visits.present")
        case .miss: tr("visits.absent")
        case .today: tr("visits.today")
        case .plan: tr("visits.planned")
        case .none: nil
        }
    }
}
