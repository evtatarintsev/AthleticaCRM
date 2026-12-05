import SwiftUI

/// Заглушка входа до подключения `SignInView`.
struct SignInPlaceholder: View {
    let model: AppModel

    var body: some View {
        Text(tr("app.brand"))
            .font(.title)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.background)
    }
}

/// Заглушка экрана раздела с заголовком [title].
struct SectionPlaceholder: View {
    let title: String

    var body: some View {
        Text(title)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Palette.background)
            .navigationTitle(title)
    }
}

/// Заглушка «Ещё»: переходы к вложенным экранам и выход.
struct MorePlaceholder: View {
    let model: AppModel

    var body: some View {
        List {
            NavigationLink(value: Page.visits) { Label(tr("more.visits"), systemImage: Icons.visits) }
            NavigationLink(value: Page.devices) { Label(tr("more.devices"), systemImage: Icons.devices) }
            NavigationLink(value: Page.policy) { Label(tr("more.policy"), systemImage: Icons.policy) }
            Button {
                Task { await model.signOut() }
            } label: {
                Label(tr("more.logout"), systemImage: Icons.logout)
            }
        }
        .navigationTitle(tr("more.title"))
    }
}
