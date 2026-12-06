import SwiftUI

/// Раздел «Ещё», как `more/More.tsx` веба: посещения, пока не работающие «Дети и организации» и «Уведомления»,
/// «Устройства и вход», политика (переходы `NavigationLink(value: Page)`) и выход через [api]; [onSignedOut]
/// убирает сеанс с устройства (`AppModel.signOut()`), даже если сервер недоступен.
struct MoreView: View {
    let api: any CabinetApi
    let onSignedOut: () async -> Void
    @State private var busy = false

    var body: some View {
        List {
            SwiftUI.Section {
                NavigationLink(value: Page.visits) { Label(tr("more.visits"), systemImage: Icons.visits) }
            }
            SwiftUI.Section {
                soon(tr("more.profiles"), icon: Icons.profiles)
                soon(tr("more.notifications"), icon: Icons.notifications)
                NavigationLink(value: Page.devices) { Label(tr("more.devices"), systemImage: Icons.devices) }
            }
            SwiftUI.Section {
                NavigationLink(value: Page.policy) { Label(tr("more.policy"), systemImage: Icons.policy) }
                Button(role: .destructive) {
                    Task { await logout() }
                } label: {
                    Label(tr("more.logout"), systemImage: Icons.logout).foregroundStyle(Palette.danger)
                }
                .disabled(busy)
            }
        }
        .scrollContentBackground(.hidden)
        .background(Palette.background)
        .navigationTitle(tr("more.title"))
    }

    /// Некликабельная строка [title] со значком [icon] и пометкой «Скоро».
    private func soon(_ title: String, icon: String) -> some View {
        HStack {
            Label(title, systemImage: icon)
            Spacer()
            Text(tr("more.soon")).font(.footnote)
        }
        .foregroundStyle(Palette.muted)
    }

    /// Завершает сеанс на сервере, затем на устройстве; без связи с сервером сеанс с устройства всё равно удаляется.
    private func logout() async {
        busy = true
        _ = await api.logout()
        await onSignedOut()
    }
}
