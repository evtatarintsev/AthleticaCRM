import SwiftUI

/// Политика обработки персональных данных: текст с сервера через [api], доступен и до входа. Открывается
/// в `NavigationStack` («Ещё» или шаг условий при входе), «Назад» — системный.
struct PolicyView: View {
    let api: any CabinetApi
    @State private var state = Loaded<ClientAppDocumentResponse>.loading
    @State private var attempt = 0

    var body: some View {
        ScrollView {
            LoadedView(state: state, retry: { attempt += 1 }) { document in
                MarkdownView(text: document.markdown).card()
            }
            .padding(16)
        }
        .background(Palette.background)
        .navigationTitle(tr("policy.title"))
        .navigationBarTitleDisplayMode(.inline)
        .task(id: attempt) {
            state = .loading
            switch await api.privacyPolicy() {
            case .success(let document): state = .ready(document)
            case .failure(let error): state = .failed(message: error.text)
            }
        }
    }
}
