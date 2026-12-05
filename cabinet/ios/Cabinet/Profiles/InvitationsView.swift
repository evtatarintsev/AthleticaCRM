import SwiftUI

/// «Вас пригласили» через [api]: неподключённые приглашения карточками организаций с «Подключить» и «Это не я»,
/// без данных клиентов. [onChanged] — человек ответил на приглашение; [onBack] — вернуться, если есть куда.
struct InvitationsView: View {
    let onBack: (() -> Void)?
    let onChanged: () -> Void
    @State private var model: InvitationsModel
    @State private var attempt = 0

    init(api: any CabinetApi, onBack: (() -> Void)?, onChanged: @escaping () -> Void) {
        self.onBack = onBack
        self.onChanged = onChanged
        _model = State(initialValue: InvitationsModel(api: api))
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    LoadedView(state: model.state, retry: { attempt += 1 }) { response in
                        Text(tr("invitations.hint")).foregroundStyle(Palette.muted)
                        ForEach(response.invitations, id: \.orgId) { invitation($0) }
                        if let error = model.error {
                            Text(error).foregroundStyle(Palette.danger)
                        }
                    }
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .background(Palette.background)
            .navigationTitle(tr("invitations.title"))
            .toolbar {
                if let onBack {
                    ToolbarItem(placement: .topBarLeading) {
                        Button(action: onBack) { Image(systemName: Icons.previous) }
                            .accessibilityLabel(tr("app.back"))
                    }
                }
            }
        }
        .tint(Palette.accent)
        .task(id: attempt) { await model.load() }
    }

    /// Карточка приглашения [it].
    private func invitation(_ it: ClientAppInvitationSchema) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 12) {
                Text(it.orgName.prefix(1))
                    .font(.headline)
                    .foregroundStyle(Palette.accentDark)
                    .frame(width: 40, height: 40)
                    .background(Palette.accentSoft, in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(it.orgName).font(.headline).foregroundStyle(Palette.text)
                    Text(
                        tr("invitations.invitedAt", it.invitedAt.formatted(.dateTime.day().month(.wide))) + " · "
                            + tr("invitations.clients", it.clientCount)
                    )
                    .font(.subheadline)
                    .foregroundStyle(Palette.muted)
                }
            }
            HStack(spacing: 8) {
                Button(tr("invitations.connect")) { answer(.connect, it.orgId) }
                    .buttonStyle(.primary)
                Button(tr("invitations.notMe")) { answer(.notMe, it.orgId) }
                    .buttonStyle(.secondary)
            }
            .disabled(model.busy)
        }
        .card()
    }

    /// Отвечает [answer] на приглашение организации [orgId].
    private func answer(_ answer: InvitationAnswer, _ orgId: OrgId) {
        Task {
            if await model.answer(answer, orgId: orgId) {
                onChanged()
            }
        }
    }
}
