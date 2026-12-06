import SwiftUI

/// Вход в кабинет по номеру через [api], как `signIn/SignIn.tsx` веба: звонком (основной способ) или кодом
/// в Telegram, с принятием условий и политикой до входа. [onSignedIn] получает токены `mobileLogin`;
/// сохранить их и открыть сеанс — забота вызывающего (`RootView`).
struct SignInView: View {
    @State private var model: SignInModel

    init(api: any CabinetApi, onSignedIn: @escaping (ClientAppTokensResponse) -> Void) {
        _model = State(initialValue: SignInModel(api: api, onSignedIn: onSignedIn))
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    content
                }
                .padding(20)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Palette.background)
            .navigationDestination(isPresented: policyShown) {
                PolicyView(api: model.api)
            }
        }
        .tint(Palette.accent)
        .task(id: model.step) {
            await model.pollCall()
        }
    }

    /// Открыт ли текст политики на шаге условий; «Назад» из политики возвращает к условиям.
    private var policyShown: Binding<Bool> {
        Binding(
            get: {
                if case .terms(_, policy: true) = model.step {
                    return true
                }
                return false
            },
            set: { model.policy($0) }
        )
    }

    @ViewBuilder private var content: some View {
        switch model.step {
        case .phone:
            phoneStep
        case .code(let verification):
            codeStep(verification)
        case .call(let verification):
            callStep(verification)
        case .terms:
            termsStep
        }
    }

    private var phoneStep: some View {
        Group {
            Label(tr("app.brand"), systemImage: "circle.fill")
                .font(.headline)
                .foregroundStyle(Palette.accent)
            Title(text: tr("signIn.phoneTitle"))
            Muted(text: tr("signIn.phoneHint"))
            TextField(tr("signIn.phoneLabel"), text: $model.phone)
                .keyboardType(.phonePad)
                .textContentType(.telephoneNumber)
                .field()
            ErrorLine(error: model.error)
            Button(tr("signIn.byCall")) { Task { await model.requestCall() } }
                .buttonStyle(.primary)
                .disabled(model.busy || blank(model.phone))
            Button(tr("signIn.byTelegram")) { Task { await model.requestCode() } }
                .buttonStyle(.secondary)
                .frame(maxWidth: .infinity)
                .disabled(model.busy || blank(model.phone))
        }
    }

    private func codeStep(_ verification: Verification) -> some View {
        Group {
            Title(text: tr("signIn.codeTitle"))
            Muted(text: tr("signIn.codeSent", verification.phone))
            TextField(tr("signIn.codeLabel"), text: $model.code)
                .keyboardType(.numberPad)
                .textContentType(.oneTimeCode)
                .onChange(of: model.code) { _, code in
                    if code.count > 6 {
                        model.code = String(code.prefix(6))
                    }
                }
                .field()
            ErrorLine(error: model.error)
            Button(tr("signIn.login")) { Task { await model.login() } }
                .buttonStyle(.primary)
                .disabled(model.busy || blank(model.code))
            RetryView(
                retryAt: verification.retryAt,
                busy: model.busy,
                actions: [
                    (tr("signIn.resend"), { await model.requestCode(verification.phone) }),
                    (tr("signIn.byCall"), { await model.requestCall(verification.phone) }),
                ]
            )
            changePhone
        }
    }

    private func callStep(_ verification: Verification) -> some View {
        let callPhone = verification.callPhone ?? ""
        return Group {
            Title(text: tr("signIn.callTitle"))
            Muted(text: tr("signIn.callHint", formatPhone(phoneDigits(verification.phone))))
            if let url = URL(string: "tel:+\(callPhone)") {
                Link(formatPhone(callPhone), destination: url)
                    .font(.title.weight(.semibold))
                    .foregroundStyle(Palette.accent)
            }
            if model.waiting {
                Muted(text: tr("signIn.callWaiting"))
            }
            ErrorLine(error: model.error)
            RetryView(
                retryAt: verification.retryAt,
                busy: model.busy,
                actions: [
                    (tr("signIn.callAgain"), { await model.requestCall(verification.phone) }),
                    (tr("signIn.byTelegram"), { await model.requestCode(verification.phone) }),
                ]
            )
            changePhone
        }
    }

    private var termsStep: some View {
        Group {
            Title(text: tr("signIn.termsTitle"))
            Muted(text: tr("signIn.termsText"))
            Button(tr("signIn.termsPolicy")) { model.policy(true) }
                .foregroundStyle(Palette.accent)
            ErrorLine(error: model.error)
            Button(tr("signIn.termsAccept")) { Task { await model.login() } }
                .buttonStyle(.primary)
                .disabled(model.busy)
        }
    }

    private var changePhone: some View {
        Button(tr("signIn.changePhone")) { model.changePhone() }
            .foregroundStyle(Palette.accent)
    }

    /// Пустая ли строка [text] без пробелов.
    private func blank(_ text: String) -> Bool {
        text.trimmingCharacters(in: .whitespaces).isEmpty
    }
}

/// Заголовок шага входа.
private struct Title: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.largeTitle.bold())
            .foregroundStyle(Palette.text)
            .accessibilityAddTraits(.isHeader)
    }
}

/// Пояснение шага входа.
private struct Muted: View {
    let text: String

    var body: some View {
        Text(text).foregroundStyle(Palette.muted)
    }
}

/// Ошибка шага [error], если есть.
private struct ErrorLine: View {
    let error: SignInError?

    var body: some View {
        if let error {
            Text(error.text)
                .foregroundStyle(Palette.danger)
                .accessibilityAddTraits(.isStaticText)
        }
    }
}

/// Отсчёт до [retryAt], затем кнопки [actions] — повтор этим же способом и переход к другому.
private struct RetryView: View {
    let retryAt: Date
    let busy: Bool
    let actions: [(String, () async -> Void)]

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            let left = Int64(max(0, retryAt.timeIntervalSince(context.date).rounded(.up)))
            if left > 0 {
                Muted(text: tr("signIn.retryIn", duration(left)))
            } else {
                VStack(alignment: .leading, spacing: 12) {
                    ForEach(actions.indices, id: \.self) { index in
                        let (label, run) = actions[index]
                        Button(label) { Task { await run() } }
                            .buttonStyle(.secondary)
                            .disabled(busy)
                    }
                }
            }
        }
    }
}

extension View {
    /// Поле ввода в белой «таблетке».
    fileprivate func field() -> some View {
        padding(.vertical, 14)
            .padding(.horizontal, 18)
            .background(Palette.surface, in: Capsule())
            .overlay(Capsule().stroke(Palette.barBorder))
    }
}
