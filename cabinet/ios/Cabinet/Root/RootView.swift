import SwiftUI

/// Раздел нижнего меню.
enum Section: Hashable, CaseIterable {
    case home, schedule, payments, chat, more

    /// Подпись раздела в меню.
    var title: String {
        switch self {
        case .home: tr("menu.home")
        case .schedule: tr("menu.schedule")
        case .payments: tr("menu.payments")
        case .chat: tr("menu.chat")
        case .more: tr("menu.more")
        }
    }

    /// Значок раздела в меню.
    var icon: String {
        switch self {
        case .home: Icons.home
        case .schedule: Icons.schedule
        case .payments: Icons.payments
        case .chat: Icons.chat
        case .more: Icons.more
        }
    }
}

/// Вложенный экран поверх раздела; «Назад» и смахивание от края — системные `NavigationStack`.
enum Page: Hashable {
    case visits, devices, policy, switcher
}

/// Корень кабинета: вход по номеру, пока на устройстве нет сеанса, иначе разделы. Сеанс удаляется выходом,
/// удалением аккаунта или отказом сервера в продлении (`AppModel.watchSignedOut`) — тогда снова вход.
/// Смена состояния пересоздаёт поддерево: после выхода и входа в другой аккаунт данные прежнего не показываются.
///
/// После входа `ProfilesView` загружает профили аккаунта и показывает приглашения или разделы выбранного профиля.
///
/// Куда подключаются экраны (пока не готовые — заглушки из `Placeholders.swift`):
/// - разделы — корень каждой вкладки в `CabinetTabs.root(_:)`, экран получает `api` и выбранный `profile`;
/// - вложенные экраны «Ещё» (посещения, устройства, политика) — `CabinetTabs.page(_:)`, переход по `NavigationLink(value: Page)`;
/// - выход и удаление аккаунта вызывают `model.signOut()`.
struct RootView: View {
    let model: AppModel

    var body: some View {
        Group {
            if model.signedIn {
                ProfilesView(model: model)
            } else {
                SignInView(api: model.api) { tokens in Task { await model.signIn(tokens) } }
            }
        }
        .task { await model.watchSignedOut() }
    }
}

/// Разделы профиля [profile]: `TabView` из пяти вкладок, в каждой свой `NavigationStack`. Над главной — шапка
/// профиля, ведущая к выбору из [profiles]; [onSelect] — выбран другой профиль, [onInvitations] — открыть приглашения.
struct CabinetTabs: View {
    let model: AppModel
    let profiles: ClientAppProfilesResponse
    let profile: ClientAppProfileSchema
    let onSelect: (ClientAppProfileSchema) -> Void
    let onInvitations: () -> Void
    @State private var selection = Section.home

    var body: some View {
        TabView(selection: $selection) {
            ForEach(Section.allCases, id: \.self) { section in
                NavigationStack {
                    root(section)
                        .navigationDestination(for: Page.self) { page($0) }
                }
                .tabItem { Label(section.title, systemImage: section.icon) }
                .tag(section)
            }
        }
        .tint(Palette.accent)
    }

    /// Корневой экран раздела [section].
    @ViewBuilder
    private func root(_ section: Section) -> some View {
        switch section {
        case .more: MorePlaceholder(model: model)
        case .home:
            SectionPlaceholder(title: section.title)
                .safeAreaInset(edge: .top) { ProfileChip(profile: profile, invitations: profiles.newInvitations) }
        case .schedule, .payments, .chat: SectionPlaceholder(title: section.title)
        }
    }

    /// Вложенный экран [page].
    @ViewBuilder
    private func page(_ page: Page) -> some View {
        switch page {
        case .visits: SectionPlaceholder(title: tr("more.visits"))
        case .devices: SectionPlaceholder(title: tr("more.devices"))
        case .policy: PolicyView(api: model.api)
        case .switcher:
            SwitcherView(profiles: profiles, current: profile, onSelect: onSelect, onInvitations: onInvitations)
        }
    }
}
