import SwiftUI

/// Главная профиля [profile] через [api]: приветствие, ближайшее занятие и медицинская справка.
/// Карточка занятия открывает расписание [onSchedule] на неделе занятия (`nil` — текущая неделя).
/// Шапка выбора профиля (7.1) и блоки абонемента, баланса и посещений (7.3) — в их разделах.
struct HomeView: View {
    let api: any CabinetApi
    let profile: ClientAppProfileSchema
    var onSchedule: (LocalDate?) -> Void = { _ in }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(tr("home.greeting")).font(.largeTitle.weight(.bold))
                    Text(tr("home.cabinetOf", profile.clientName)).foregroundStyle(Palette.muted)
                }
                .foregroundStyle(Palette.text)
                NextSessionCard(api: api, profile: profile, onOpen: onSchedule)
                CertificateView(api: api, profile: profile)
            }
            .padding(16)
        }
        .background(Palette.background)
        .toolbar(.hidden, for: .navigationBar)
    }
}

#Preview("Главная, 375 pt", traits: .fixedLayout(width: 375, height: 812)) {
    NavigationStack { HomeView(api: previewApi, profile: previewProfile) }
}
