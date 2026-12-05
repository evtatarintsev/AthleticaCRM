import SwiftUI

/// Состояние загрузки данных: ждём, ошибка с текстом или данные — как `Loaded` веба.
enum Loaded<T> {
    /// Запрос идёт.
    case loading
    /// Запрос не удался; [message] — текст для человека.
    case failed(message: String)
    /// Данные.
    case ready(T)
}

extension Loaded: Sendable where T: Sendable {}

/// Ошибка загрузки [message] с кнопкой повтора [retry] — порт `ui/Failure.tsx`.
struct FailureView: View {
    let message: String
    let retry: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(message)
                .foregroundStyle(Palette.text)
                .accessibilityAddTraits(.isStaticText)
            Button(tr("app.retry"), action: retry)
                .buttonStyle(.secondary)
        }
        .card()
    }
}

/// Вид состояния [state]: индикатор, ошибка с повтором [retry] или содержимое [content] готовых данных.
struct LoadedView<T, Content: View>: View {
    let state: Loaded<T>
    let retry: () -> Void
    @ViewBuilder let content: (T) -> Content

    var body: some View {
        switch state {
        case .loading:
            ProgressView(tr("app.loading"))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 32)
        case .failed(let message):
            FailureView(message: message, retry: retry)
        case .ready(let value):
            content(value)
        }
    }
}
