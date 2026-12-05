import SwiftUI

/// Заглушка раздела «Чат» до API переписки (`client-app-chat`), как `chat/Chat.tsx` веба: шапка с организацией
/// профиля [profile], статичный пример переписки и выключенное поле ввода с подписью «скоро». Запросов к серверу нет.
struct ChatView: View {
    let profile: ClientAppProfileSchema

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                HStack(spacing: 12) {
                    Text(profile.orgName.prefix(1))
                        .font(.title3.weight(.semibold))
                        .foregroundStyle(.white)
                        .frame(width: 44, height: 44)
                        .background(Palette.accentGradient, in: Circle())
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(profile.orgName).font(.headline).foregroundStyle(Palette.text)
                        Text(tr("chat.replies")).font(.footnote).foregroundStyle(Palette.muted)
                    }
                }
                .card()
                Text(tr("chat.yesterday"))
                    .font(.footnote)
                    .foregroundStyle(Palette.muted)
                    .frame(maxWidth: .infinity)
                Bubble(author: tr("chat.admin"), text: tr("chat.message1"), mine: false)
                Bubble(author: nil, text: tr("chat.message2"), mine: true)
                Bubble(author: nil, text: tr("chat.message3"), mine: false)
            }
            .padding(16)
        }
        .safeAreaInset(edge: .bottom) { composer }
        .background(Palette.background)
        .navigationTitle(tr("menu.chat"))
        .navigationBarTitleDisplayMode(.inline)
    }

    /// Выключенное поле ввода с кнопкой отправки и подписью, что переписка скоро появится.
    private var composer: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                TextField(tr("chat.placeholder"), text: .constant(""))
                    .padding(.vertical, 10)
                    .padding(.horizontal, 16)
                    .background(Palette.surface, in: Capsule())
                Button {
                } label: {
                    Image(systemName: Icons.send)
                        .foregroundStyle(.white)
                        .frame(width: 44, height: 44)
                        .background(Palette.accent, in: Circle())
                }
                .accessibilityLabel(tr("chat.send"))
            }
            .disabled(true)
            .opacity(0.6)
            Text(tr("chat.soon")).font(.footnote).foregroundStyle(Palette.muted)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .background(Palette.background)
    }
}

/// Сообщение [text] переписки; [author] — подпись над текстом, [mine] — своё сообщение справа.
private struct Bubble: View {
    let author: String?
    let text: String
    let mine: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let author {
                Text(author).font(.footnote.weight(.semibold))
            }
            Text(text)
        }
        .foregroundStyle(mine ? .white : Palette.text)
        .padding(.vertical, 10)
        .padding(.horizontal, 14)
        .background(
            mine ? Palette.accent : Palette.surface, in: RoundedRectangle(cornerRadius: 20, style: .continuous)
        )
        .frame(maxWidth: 300, alignment: .leading)
        .frame(maxWidth: .infinity, alignment: mine ? .trailing : .leading)
    }
}
