import Foundation
import Observation

/// Начатое подтверждение номера: версия условий, момент, когда можно запросить снова, номер и секрет звонка.
struct Verification: Hashable, Sendable {
    /// Номер, как его ввёл человек.
    let phone: String
    /// Текущая версия условий.
    let termsVersion: String
    /// Когда можно запросить новый код или звонок.
    let retryAt: Date
    /// Номер для звонка цифрами; `nil` — код в Telegram.
    let callPhone: String?
    /// Секрет попытки звонка: сервер входит по звонку только с ним.
    var callSecret: String?
}

/// Шаг входа: номер, ввод кода, ожидание звонка или принятие условий перед повтором входа.
enum SignInStep: Hashable, Sendable {
    /// Ввод номера.
    case phone
    /// Ввод кода из Telegram.
    case code(Verification)
    /// Ожидание звонка на `Verification.callPhone`.
    case call(Verification)
    /// Принятие условий; `policy` — открыт текст политики.
    case terms(Verification, policy: Bool)
}

/// Ошибка шага входа.
enum SignInError: Hashable, Sendable {
    /// Ошибка API.
    case api(ApiError)
    /// Запросить снова можно через столько секунд.
    case retryIn(seconds: Int64)
    /// Время ожидания звонка вышло.
    case callExpired

    /// Текст ошибки для показа.
    var text: String {
        switch self {
        case .api(let error): error.text
        case .retryIn(let seconds): tr("signIn.retryIn", duration(seconds))
        case .callExpired: tr("signIn.callExpired")
        }
    }
}

/// Вход по номеру через [api], как `signIn/SignIn.tsx` веба: звонком (основной способ) или кодом в Telegram.
/// Шаг звонка опрашивает сервер в `pollCall()`, который экран запускает в `.task(id: step)`: смена шага или
/// уход с экрана отменяют задачу и опрос. Условия показываются, только если сервер ответил
/// `CLIENT_APP_TERMS_REQUIRED`. Токены входа передаются в [onSignedIn]; [sleep] — пауза между опросами,
/// [now] — часы (подменяются в тестах).
@MainActor
@Observable
final class SignInModel {
    /// Пауза между опросами шага звонка.
    static let pollInterval = Duration.milliseconds(2_500)

    /// Текущий шаг.
    private(set) var step = SignInStep.phone
    /// Введённый номер.
    var phone = ""
    /// Введённый код.
    var code = ""
    /// Ошибка шага.
    private(set) var error: SignInError?
    /// Идёт запрос.
    private(set) var busy = false
    /// Ждём звонка и опрашиваем сервер.
    private(set) var waiting = false

    /// API входа; экран открывает через него и политику.
    @ObservationIgnored let api: any CabinetApi
    @ObservationIgnored private let onSignedIn: (ClientAppTokensResponse) -> Void
    @ObservationIgnored private let sleep: (Duration) async throws -> Void
    @ObservationIgnored private let now: () -> Date

    init(
        api: any CabinetApi,
        onSignedIn: @escaping (ClientAppTokensResponse) -> Void,
        sleep: @escaping (Duration) async throws -> Void = { try await Task.sleep(for: $0) },
        now: @escaping () -> Date = Date.init
    ) {
        self.api = api
        self.onSignedIn = onSignedIn
        self.sleep = sleep
        self.now = now
    }

    /// Возврат к вводу номера.
    func changePhone() {
        move(.phone, waiting: false, error: nil)
    }

    /// Открывает ([open]) или закрывает текст политики на шаге условий.
    func policy(_ open: Bool) {
        if case .terms(let verification, _) = step {
            step = .terms(verification, policy: open)
        }
    }

    /// Запрашивает код в Telegram на номер [target] (по умолчанию — введённый); лимит частоты — ошибка с временем до повтора.
    func requestCode(_ target: String? = nil) async {
        let target = target ?? phone
        await busyWhile {
            switch await api.requestCode(body: ClientAppRequestCodeRequest(phone: target)) {
            case .failure(let error):
                self.error = .api(error)
            case .success(let issue) where !issue.sent:
                self.error = .retryIn(seconds: issue.retryAfterSeconds)
            case .success(let issue):
                code = ""
                move(
                    .code(verification(target, issue.termsVersion, issue.retryAfterSeconds, nil)), waiting: false,
                    error: nil)
            }
        }
    }

    /// Запрашивает звонок для номера [target] (по умолчанию — введённый); лимит частоты — ошибка с временем до повтора.
    func requestCall(_ target: String? = nil) async {
        let target = target ?? phone
        await busyWhile {
            switch await api.requestCall(body: ClientAppRequestCallRequest(phone: target)) {
            case .failure(let error):
                self.error = .api(error)
            case .success(let call):
                guard let callPhone = call.callPhone else {
                    self.error = .retryIn(seconds: call.retryAfterSeconds)
                    return
                }
                move(
                    .call(verification(target, call.termsVersion, call.retryAfterSeconds, callPhone, call.callSecret)),
                    waiting: true,
                    error: nil)
            }
        }
    }

    /// Входит с введённым кодом; на шаге условий — с принятой версией условий.
    func login() async {
        switch step {
        case .code(let verification):
            await busyWhile { await login(verification, acceptedTermsVersion: nil, quiet: false) }
        case .terms(let verification, _):
            await busyWhile { await login(verification, acceptedTermsVersion: verification.termsVersion, quiet: false) }
        case .phone, .call:
            break
        }
    }

    /// Опрос входа по звонку раз в `pollInterval`, пока шаг — тот же звонок и ждём его; заканчивается входом,
    /// сменой шага или отменой задачи.
    func pollCall() async {
        guard case .call(let verification) = step else {
            return
        }
        while waiting, step == .call(verification) {
            do {
                try await sleep(Self.pollInterval)
            } catch {
                return
            }
            guard !Task.isCancelled, waiting, step == .call(verification) else {
                return
            }
            await login(verification, acceptedTermsVersion: nil, quiet: true)
        }
    }

    /// Входит номером [current] — с кодом формы или по звонку; [acceptedTermsVersion] — принятая версия условий.
    /// Пока звонка нет, [quiet] — повторный опрос без ошибки на экране. Отказ, пришедший после ухода с шага,
    /// шаг не меняет.
    private func login(_ current: Verification, acceptedTermsVersion: String?, quiet: Bool) async {
        if !quiet {
            error = nil
        }
        let started = step
        let byCall = current.callPhone != nil
        let request = ClientAppLoginRequest(
            phone: current.phone, code: byCall ? nil : code, acceptedTermsVersion: acceptedTermsVersion,
            callSecret: current.callSecret)
        let failure: ApiError
        switch await api.mobileLogin(body: request) {
        case .success(let tokens):
            waiting = false
            onSignedIn(tokens)
            return
        case .failure(let error):
            failure = error
        }
        guard step == started else {
            return
        }
        var errorCode: String?
        if case .business(_, let code, _) = failure {
            errorCode = code
        }
        if errorCode == "CLIENT_APP_TERMS_REQUIRED" {
            move(.terms(current, policy: false), waiting: false, error: nil)
        } else if byCall, errorCode == "CLIENT_APP_CALL_PENDING" || failure == .unavailable {
            move(.call(current), waiting: true, error: error)
        } else {
            let next = errorCode == nil ? step : byCall ? .call(current) : .code(current)
            let shown: SignInError = byCall && errorCode == "CLIENT_APP_CODE_EXPIRED" ? .callExpired : .api(failure)
            move(next, waiting: false, error: shown)
        }
    }

    /// Переходит на шаг [next]; опрос звонка идёт, пока шаг — звонок и [waiting] (его ведёт `pollCall()`).
    private func move(_ next: SignInStep, waiting: Bool, error: SignInError?) {
        step = next
        self.waiting = waiting
        self.error = error
    }

    /// Подтверждение номера [target] с повтором через [retryAfterSeconds]; [callSecret] — секрет попытки звонка.
    private func verification(
        _ target: String, _ termsVersion: String, _ retryAfterSeconds: Int64, _ callPhone: String?,
        _ callSecret: String? = nil
    )
        -> Verification
    {
        Verification(
            phone: target,
            termsVersion: termsVersion,
            retryAt: now().addingTimeInterval(TimeInterval(retryAfterSeconds)),
            callPhone: callPhone,
            callSecret: callSecret
        )
    }

    /// Выполняет запрос [block]; пока он идёт — `busy`, ошибка прошлого запроса сбрасывается.
    private func busyWhile(_ block: () async -> Void) async {
        busy = true
        error = nil
        await block()
        busy = false
    }
}
