import SwiftUI

/// «Устройства и вход» через [api]: это устройство, завершение всех других сеансов с подтверждением,
/// активные сеансы с завершением без подтверждения, номер входа и удаление аккаунта. После удаления
/// [onDeleted] убирает сеанс с устройства (`AppModel.signOut()`).
struct DevicesView: View {
    @State private var model: DevicesModel

    init(api: any CabinetApi, onDeleted: @escaping () async -> Void) {
        _model = State(initialValue: DevicesModel(api: api, onDeleted: onDeleted))
    }

    var body: some View {
        Group {
            switch model.state {
            case .ready(let response):
                sessions(response)
            case .loading, .failed:
                ScrollView {
                    LoadedView(state: model.state, retry: { Task { await model.retry() } }) { _ in EmptyView() }
                        .padding(16)
                }
            }
        }
        .background(Palette.background)
        .navigationTitle(tr("devices.title"))
        .navigationBarTitleDisplayMode(.inline)
        .task { await model.load() }
    }

    /// Открыто ли подтверждение [action].
    private func confirming(_ action: DevicesConfirm) -> Binding<Bool> {
        Binding(get: { model.confirm == action }, set: { model.confirm = $0 ? action : nil })
    }

    /// Список сеансов [response].
    private func sessions(_ response: ClientAppSessionsResponse) -> some View {
        let others = response.sessions.filter { !$0.current }
        let now = Date.now
        return List {
            SwiftUI.Section {
                ForEach(response.sessions.filter(\.current), id: \.id) { session in
                    DeviceRow(session: session, detail: session.ip ?? "")
                }
                if others.isEmpty {
                    Text(tr("devices.noOthers")).foregroundStyle(Palette.muted)
                } else {
                    Button(tr("devices.terminateOthers"), role: .destructive) { model.confirm = .others }
                        .disabled(model.busy)
                        .confirmationDialog(
                            tr("devices.terminateOthersQuestion"), isPresented: confirming(.others),
                            titleVisibility: .visible
                        ) {
                            Button(tr("devices.terminateOthersConfirm"), role: .destructive) {
                                Task { await model.terminateOthers() }
                            }
                            Button(tr("devices.cancel"), role: .cancel) {}
                        }
                }
            } header: {
                Text(tr("devices.current"))
            } footer: {
                if !others.isEmpty {
                    Text(tr("devices.terminateOthersHint"))
                }
            }
            if !others.isEmpty {
                SwiftUI.Section(tr("devices.active")) {
                    ForEach(others, id: \.id) { session in
                        DeviceRow(
                            session: session,
                            detail: [session.ip, ago(session.lastSeenAt, now: now)].compactMap { $0 }
                                .joined(separator: " · ")
                        ) {
                            Button {
                                Task { await model.terminate(session.id) }
                            } label: {
                                Image(systemName: Icons.close)
                            }
                            .buttonStyle(.borderless)
                            .disabled(model.busy)
                            .accessibilityLabel(
                                tr("devices.terminateNamed", session.deviceName ?? tr("devices.unknown")))
                        }
                    }
                }
            }
            SwiftUI.Section {
                Button(tr("devices.delete"), role: .destructive) { model.confirm = .delete }
                    .disabled(model.busy)
                    .confirmationDialog(
                        tr("devices.delete"), isPresented: confirming(.delete), titleVisibility: .visible
                    ) {
                        Button(tr("devices.deleteConfirm"), role: .destructive) {
                            Task { await model.deleteAccount() }
                        }
                        Button(tr("devices.cancel"), role: .cancel) {}
                    } message: {
                        Text(tr("devices.deleteWarning"))
                    }
            } header: {
                Text(tr("devices.phone", formatPhone(response.phone)))
                    .textCase(nil)
            } footer: {
                if let error = model.error {
                    Text(error).foregroundStyle(Palette.danger)
                }
            }
        }
        .scrollContentBackground(.hidden)
        .refreshable { await model.load() }
    }
}

/// Строка сеанса [session]: значок системы, имя устройства, подпись [detail] и необязательное действие [action].
private struct DeviceRow<Action: View>: View {
    let session: ClientAppSessionSchema
    let detail: String
    @ViewBuilder var action: () -> Action

    init(session: ClientAppSessionSchema, detail: String, @ViewBuilder action: @escaping () -> Action) {
        self.session = session
        self.detail = detail
        self.action = action
    }

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: session.platform.icon)
                .foregroundStyle(Palette.accent)
                .frame(width: 28)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(session.deviceName ?? tr("devices.unknown"))
                    .foregroundStyle(Palette.text)
                if !detail.isEmpty {
                    Text(detail).font(.footnote).foregroundStyle(Palette.muted)
                }
            }
            Spacer(minLength: 8)
            action()
        }
    }
}

extension DeviceRow where Action == EmptyView {
    init(session: ClientAppSessionSchema, detail: String) {
        self.init(session: session, detail: detail) { EmptyView() }
    }
}

extension DevicePlatform {
    /// Значок SF Symbols системы — как `PlatformIcon` веба.
    var icon: String {
        switch self {
        case .ios, .android: "iphone"
        case .macos: "laptopcomputer"
        case .windows, .linux: "desktopcomputer"
        case .other: "questionmark.circle"
        }
    }
}
