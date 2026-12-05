import SwiftUI

/// Раздел «Расписание» профиля [profile] через [api]: неделя со стрелками и занятия недели списком
/// с заголовками дней; «Не придём» / отмена предупреждения у запланированных и ещё не начавшихся.
/// [initialDate] — день недели, которую открыть первой (`nil` — текущая неделя); чтобы открыть другую неделю
/// с главной, корень пересоздаёт экран (`.id(date)`).
struct ScheduleView: View {
    @State private var model: ScheduleModel

    init(api: any CabinetApi, profile: ClientAppProfileSchema, initialDate: LocalDate? = nil) {
        _model = State(initialValue: ScheduleModel(api: api, profile: profile, weekOf: initialDate))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                LoadedView(state: model.state, retry: { Task { await model.load() } }) { week in
                    WeekContent(week: week, model: model)
                }
            }
            .padding(16)
        }
        .background(Palette.background)
        .navigationTitle(tr("schedule.title"))
        .task(id: model.weekOf) { await model.load() }
    }
}

/// Неделя [week]: стрелки, дни с занятиями и ошибка последнего действия [model].
private struct WeekContent: View {
    let week: ClientAppScheduleResponse
    let model: ScheduleModel

    var body: some View {
        HStack(spacing: 8) {
            arrow(Icons.previous, label: "schedule.previous", weeks: -1)
            Text(weekRange(week.weekStart))
                .font(.headline)
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
            arrow(Icons.next, label: "schedule.following", weeks: 1)
        }
        let days = sessionsByDay(week.sessions)
        if days.isEmpty {
            Text(tr("schedule.empty")).foregroundStyle(Palette.muted)
        }
        ForEach(days, id: \.date) { day in
            Text(dayTitle(day.date, today: week.today))
                .font(.headline)
                .foregroundStyle(Palette.text)
                .padding(.top, 8)
            ForEach(day.sessions, id: \.sessionId) { session in
                SessionCard(session: session, today: week.today, model: model)
            }
        }
        if let error = model.error {
            Text(error).foregroundStyle(Palette.danger)
        }
    }

    /// Круглая кнопка со значком [icon] и подписью [label]: сдвиг на [weeks] недель.
    private func arrow(_ icon: String, label: String, weeks: Int) -> some View {
        Button {
            model.shift(weeks: weeks)
        } label: {
            Image(systemName: icon)
                .font(.body.weight(.semibold))
                .frame(width: 44, height: 44)
                .background(Palette.surface, in: Circle())
        }
        .accessibilityLabel(tr(label))
    }
}

/// Карточка занятия [session]: время, группа, зал и тренеры, метки и «Не придём» / отмена через [model].
private struct SessionCard: View {
    let session: ClientAppScheduleSessionSchema
    let today: LocalDate
    let model: ScheduleModel

    var body: some View {
        HStack(alignment: .top, spacing: 16) {
            VStack(alignment: .leading, spacing: 2) {
                Text(session.startTime.hhmm).font(.headline)
                Text(session.endTime.hhmm).foregroundStyle(Palette.muted)
            }
            VStack(alignment: .leading, spacing: 6) {
                if let group = session.groupName {
                    Text(group).font(.headline)
                }
                Text(session.place).foregroundStyle(Palette.muted)
                SessionMarks(session: session, today: today)
                if session.noticeOpen {
                    if session.absenceNoticeAt == nil {
                        Button(tr("schedule.notify")) { Task { await model.notify(session) } }
                            .buttonStyle(.secondary)
                    } else {
                        Button(tr("schedule.cancelNotice")) { Task { await model.cancelNotice(session) } }
                            .foregroundStyle(Palette.accent)
                    }
                }
            }
            .disabled(model.busy)
        }
        .foregroundStyle(Palette.text)
        .strikethrough(session.status == .cancelled)
        .card()
        .opacity(session.status == .scheduled ? 1 : 0.6)
    }
}

/// Метки занятия [session]: отмена, перенос с прежним временем, проведение, предупреждение.
struct SessionMarks: View {
    let session: ClientAppScheduleSessionSchema
    let today: LocalDate

    var body: some View {
        if session.status == .cancelled {
            Tag(text: tr("schedule.cancelled"), color: Palette.danger, background: Palette.dangerSoft)
        }
        if let moved = session.movedFromText(today: today) {
            Tag(text: tr("schedule.movedFrom", moved), color: Palette.warningText, background: Palette.warningSoft)
        }
        if session.status == .completed {
            Tag(text: tr("schedule.completed"), color: Palette.text, background: Palette.neutralSoft)
        }
        if session.absenceNoticeAt != nil {
            Tag(text: tr("schedule.notified"), color: Palette.accentDark, background: Palette.accentSoft)
        }
    }
}

/// Метка [text] цвета [color] на фоне [background].
struct Tag: View {
    let text: String
    let color: Color
    let background: Color

    var body: some View {
        Text(text)
            .font(.footnote.weight(.semibold))
            .foregroundStyle(color)
            .padding(.vertical, 4)
            .padding(.horizontal, 10)
            .background(background, in: Capsule())
    }
}

/// Карточка ближайшего занятия профиля [profile] на главной: день и время, группа, зал и тренер, метка
/// «Вы предупредили клуб». Вся карточка открывает расписание [onOpen] на неделе занятия; без занятия —
/// на текущей неделе (`nil`).
struct NextSessionCard: View {
    let api: any CabinetApi
    let profile: ClientAppProfileSchema
    let onOpen: (LocalDate?) -> Void
    @State private var state = Loaded<ClientAppScheduleResponse>.loading
    @State private var attempt = 0

    var body: some View {
        LoadedView(state: state, retry: { attempt += 1 }) { week in
            Button {
                onOpen(week.next?.date)
            } label: {
                if let next = week.next {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(tr("schedule.next")).font(.footnote.weight(.semibold)).opacity(0.8)
                        Text("\(dayTitle(next.date, today: week.today)), \(next.startTime.hhmm)")
                            .font(.title3.weight(.bold))
                        Text(([next.groupName].compactMap { $0 } + [next.place]).joined(separator: " · "))
                        if next.absenceNoticeAt != nil {
                            Tag(text: tr("schedule.notified"), color: .white, background: .white.opacity(0.2))
                        }
                    }
                    .foregroundStyle(.white)
                    .multilineTextAlignment(.leading)
                    .padding(20)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Palette.accentGradient, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
                } else {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(tr("schedule.next")).font(.headline)
                        Text(tr("schedule.noNext")).foregroundStyle(Palette.muted)
                    }
                    .foregroundStyle(Palette.text)
                    .card()
                }
            }
            .buttonStyle(.plain)
        }
        .task(id: attempt) {
            state = .loading
            switch await api.schedule(orgId: profile.orgId, clientId: profile.clientId, weekOf: nil) {
            case .success(let week): state = .ready(week)
            case .failure(let error): state = .failed(message: error.text)
            }
        }
    }
}

#Preview("Расписание, 375 pt", traits: .fixedLayout(width: 375, height: 812)) {
    NavigationStack { ScheduleView(api: previewApi, profile: previewProfile) }
}
