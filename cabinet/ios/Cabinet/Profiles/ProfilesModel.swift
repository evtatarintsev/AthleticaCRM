import Foundation
import Observation

/// Что показать вошедшему человеку после загрузки профилей.
enum ProfilesScreen {
    /// Профили загружаются.
    case loading
    /// Профили не загрузились; [message] — текст для человека.
    case failed(message: String)
    /// «Вас пригласили»; [canGoBack] — есть выбранный профиль, к которому можно вернуться.
    case invitations(canGoBack: Bool)
    /// Ни профилей, ни приглашений.
    case empty
    /// Разделы профиля [profile]; [profiles] — все профили аккаунта и число приглашений.
    case sections(ClientAppProfilesResponse, profile: ClientAppProfileSchema)
}

/// Профили аккаунта через [api] и выбор одного из них, как `Cabinet` в `profiles/Cabinet.tsx` веба:
/// выбор запоминается в [store]; без подключённых профилей, но с приглашениями открываются приглашения.
/// Экран загружает профили в `.task(id: attempt)`: смена `attempt` перезагружает их.
@MainActor
@Observable
final class ProfilesModel {
    /// Загруженные профили.
    private(set) var state = Loaded<ClientAppProfilesResponse>.loading
    /// Выбор профиля; `nil` — первый профиль.
    private(set) var selection: ProfileKey?
    /// Человек открыл приглашения из выбора профиля.
    var connecting = false
    /// Номер загрузки; увеличение перезагружает профили.
    private(set) var attempt = 0

    @ObservationIgnored private let api: any CabinetApi
    @ObservationIgnored private let store: ProfileStore

    init(api: any CabinetApi, store: ProfileStore) {
        self.api = api
        self.store = store
        selection = store.stored()
    }

    /// Текущий экран по загруженным профилям, выбору и открытым приглашениям.
    var screen: ProfilesScreen {
        switch state {
        case .loading: return .loading
        case .failed(let message): return .failed(message: message)
        case .ready(let profiles):
            let profile = selectedProfile(profiles.profiles, selection: selection)
            if connecting || (profile == nil && profiles.newInvitations > 0) {
                return .invitations(canGoBack: profile != nil)
            }
            guard let profile else {
                return .empty
            }
            return .sections(profiles, profile: profile)
        }
    }

    /// Загружает профили аккаунта.
    func load() async {
        state = .loading
        switch await api.profiles() {
        case .success(let profiles): state = .ready(profiles)
        case .failure(let error): state = .failed(message: error.text)
        }
    }

    /// Перезагружает профили.
    func reload() {
        attempt += 1
    }

    /// Выбирает профиль [profile] и запоминает выбор на устройстве.
    func select(_ profile: ClientAppProfileSchema) {
        let key = ProfileKey(profile)
        store.store(key)
        selection = key
    }

    /// Человек ответил на приглашение: закрывает приглашения и перезагружает профили.
    func answered() {
        connecting = false
        reload()
    }
}

extension ProfileKey {
    /// Ключ профиля [profile].
    init(_ profile: ClientAppProfileSchema) {
        self.init(orgId: profile.orgId, clientId: profile.clientId)
    }
}

/// Ответ на приглашение.
enum InvitationAnswer {
    /// «Подключить».
    case connect
    /// «Это не я».
    case notMe
}

/// Неподключённые приглашения через [api], как `Invitations` в `profiles/Cabinet.tsx` веба.
@MainActor
@Observable
final class InvitationsModel {
    /// Загруженные приглашения.
    private(set) var state = Loaded<ClientAppInvitationsResponse>.loading
    /// Ошибка ответа на приглашение.
    private(set) var error: String?
    /// Идёт ответ на приглашение.
    private(set) var busy = false

    @ObservationIgnored private let api: any CabinetApi

    init(api: any CabinetApi) {
        self.api = api
    }

    /// Загружает приглашения.
    func load() async {
        state = .loading
        switch await api.invitations() {
        case .success(let invitations): state = .ready(invitations)
        case .failure(let error): state = .failed(message: error.text)
        }
    }

    /// Отвечает [answer] на приглашение организации [orgId]; `true` — ответ принят.
    func answer(_ answer: InvitationAnswer, orgId: OrgId) async -> Bool {
        busy = true
        error = nil
        let body = ClientAppInvitationRequest(orgId: orgId)
        let result =
            switch answer {
            case .connect: await api.connect(body: body)
            case .notMe: await api.notMe(body: body)
            }
        busy = false
        switch result {
        case .success: return true
        case .failure(let failure):
            error = failure.text
            return false
        }
    }
}
