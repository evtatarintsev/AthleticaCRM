import SwiftUI

/// Кабинет вошедшего человека: профили аккаунта, неподключённые приглашения и разделы выбранного профиля.
/// Смена профиля пересоздаёт разделы: данные прежнего профиля не показываются.
struct ProfilesView: View {
    let model: AppModel
    @State private var profiles: ProfilesModel

    init(model: AppModel) {
        self.model = model
        _profiles = State(initialValue: ProfilesModel(api: model.api, store: model.profiles))
    }

    var body: some View {
        content
            .task(id: profiles.attempt) { await profiles.load() }
    }

    @ViewBuilder
    private var content: some View {
        switch profiles.screen {
        case .loading:
            ProgressView(tr("app.loading"))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Palette.background)
        case .failed(let message):
            FailureView(message: message, retry: profiles.reload)
                .padding(16)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Palette.background)
        case .invitations(let canGoBack):
            InvitationsView(
                api: model.api,
                onBack: canGoBack ? { profiles.connecting = false } : nil,
                onChanged: profiles.answered)
        case .empty:
            Text(tr("profiles.empty"))
                .foregroundStyle(Palette.text)
                .card()
                .padding(16)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Palette.background)
        case .sections(let all, let profile):
            CabinetTabs(
                model: model,
                profiles: all,
                profile: profile,
                onSelect: profiles.select,
                onInvitations: { profiles.connecting = true }
            )
            .id(ProfileKey(profile))
        }
    }
}

/// Инициалы имени [name]: «Иван Петров» → «ИП».
func initials(_ name: String) -> String {
    String(name.split(whereSeparator: \.isWhitespace).prefix(2).compactMap(\.first)).uppercased()
}

/// Шапка главной с профилем [profile] и бейджем [invitations] новых приглашений; ведёт к выбору профиля.
struct ProfileChip: View {
    let profile: ClientAppProfileSchema
    let invitations: Int

    var body: some View {
        NavigationLink(value: Page.switcher) {
            HStack(spacing: 12) {
                Text(initials(profile.clientName))
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(Palette.accentDark)
                    .frame(width: 40, height: 40)
                    .background(Palette.accentSoft, in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(profile.clientName).font(.headline).foregroundStyle(Palette.text)
                    Text(profile.orgName).font(.subheadline).foregroundStyle(Palette.muted)
                }
                Image(systemName: Icons.expand).foregroundStyle(Palette.muted)
                Spacer(minLength: 0)
                if invitations > 0 {
                    Badge(count: invitations)
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(tr("profiles.switch"))
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .background(Palette.background)
    }
}

/// Счётчик [count] на акцентной капсуле.
struct Badge: View {
    let count: Int

    var body: some View {
        Text("\(count)")
            .font(.caption.weight(.bold))
            .foregroundStyle(.white)
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .background(Palette.danger, in: Capsule())
    }
}

/// Выбор профиля: подключённые профили [profiles] по организациям, текущий [current] отмечен, и пункт
/// «Новые приглашения» со счётчиком, если они есть. [onSelect] — выбран профиль, [onInvitations] — открыть приглашения.
struct SwitcherView: View {
    let profiles: ClientAppProfilesResponse
    let current: ClientAppProfileSchema
    let onSelect: (ClientAppProfileSchema) -> Void
    let onInvitations: () -> Void

    /// Профили, сгруппированные по организациям в порядке ответа.
    private var orgs: [[ClientAppProfileSchema]] {
        profiles.profiles.reduce(into: [[ClientAppProfileSchema]]()) { groups, profile in
            if let index = groups.firstIndex(where: { $0.first?.orgId == profile.orgId }) {
                groups[index].append(profile)
            } else {
                groups.append([profile])
            }
        }
    }

    var body: some View {
        List {
            ForEach(orgs, id: \.first?.orgId) { inOrg in
                SwiftUI.Section(inOrg.first?.orgName ?? "") {
                    ForEach(inOrg, id: \.clientId) { profile in
                        Button {
                            onSelect(profile)
                        } label: {
                            HStack {
                                Text(profile.clientName).foregroundStyle(Palette.text)
                                Spacer()
                                if ProfileKey(profile) == ProfileKey(current) {
                                    Image(systemName: "checkmark").foregroundStyle(Palette.accent)
                                }
                            }
                        }
                        .accessibilityAddTraits(ProfileKey(profile) == ProfileKey(current) ? .isSelected : [])
                    }
                }
            }
            if profiles.newInvitations > 0 {
                Button(action: onInvitations) {
                    HStack {
                        Text(tr("profiles.newInvitations")).foregroundStyle(Palette.text)
                        Spacer()
                        Badge(count: profiles.newInvitations)
                    }
                }
            }
            SwiftUI.Section {
            } footer: {
                Text(tr("profiles.isolation"))
            }
        }
        .navigationTitle(tr("profiles.title"))
        .navigationBarTitleDisplayMode(.inline)
    }
}
