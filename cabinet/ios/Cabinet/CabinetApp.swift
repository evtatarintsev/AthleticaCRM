import SwiftUI

/// Приложение кабинета: собирает зависимости один раз на процесс, без DI-фреймворка.
@main
struct CabinetApp: App {
    @State private var model = AppModel.live()

    var body: some Scene {
        WindowGroup {
            RootView(model: model)
        }
    }
}

/// Зависимости и состояние «вошёл / не вошёл» приложения.
@MainActor
@Observable
final class AppModel {
    /// Клиентский API кабинета.
    let api: any CabinetApi
    /// Транспорт с сеансом: вход, выход и событие отказа в продлении.
    let transport: AuthorizedTransport
    /// Выбранный профиль на устройстве.
    let profiles: ProfileStore
    /// Есть ли сеанс; `false` — показывается вход.
    var signedIn: Bool

    init(api: any CabinetApi, transport: AuthorizedTransport, profiles: ProfileStore, signedIn: Bool) {
        self.api = api
        self.transport = transport
        self.profiles = profiles
        self.signedIn = signedIn
    }

    /// Открывает сеанс с токенами входа [tokens] (ответ `mobileLogin`).
    func signIn(_ tokens: ClientAppTokensResponse) async {
        await transport.signIn(Tokens(accessToken: tokens.accessToken, refreshToken: tokens.refreshToken))
        signedIn = true
    }

    /// Удаляет сеанс с устройства: выход или удаление аккаунта.
    func signOut() async {
        await transport.signOut()
        signedIn = false
    }

    /// Показывает вход после каждого отказа сервера в продлении сеанса.
    func watchSignedOut() async {
        for await _ in transport.signedOut {
            signedIn = false
        }
    }

    /// Зависимости приложения: адрес API из `ApiURL` в `Info.plist`, сеанс в Keychain, `URLSession`.
    static func live() -> AppModel {
        let defaults = UserDefaults.standard
        let sessions = KeychainSessionStore()
        clearSessionOnFirstLaunch(sessions, defaults: defaults)
        let baseURL = Bundle.main.object(forInfoDictionaryKey: "ApiURL").flatMap { URL(string: "\($0)") }!
        let transport = AuthorizedTransport(
            base: URLSessionTransport(session: .shared),
            baseURL: baseURL,
            sessions: sessions,
            userAgent: userAgent(),
            language: Bundle.main.preferredLocalizations.first ?? "ru")
        return AppModel(
            api: URLSessionCabinetApi(client: ApiClient(baseURL: baseURL, transport: transport)),
            transport: transport,
            profiles: ProfileStore(defaults: defaults),
            signedIn: sessions.load() != nil)
    }

    /// `User-Agent` вида `Athletica/0.1 (iPhone; iOS 27.0; iPhone17,3)`: по `iPhone` сервер подписывает сеанс системой «iOS».
    private static func userAgent() -> String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"
        var system = utsname()
        uname(&system)
        let model = withUnsafeBytes(of: system.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        return "Athletica/\(version) (iPhone; iOS \(UIDevice.current.systemVersion); \(model))"
    }
}
