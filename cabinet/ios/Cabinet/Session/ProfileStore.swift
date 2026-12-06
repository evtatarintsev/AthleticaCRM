import Foundation

/// Выбранный профиль: клиент в организации.
struct ProfileKey: Codable, Hashable, Sendable {
    /// Организация профиля.
    let orgId: OrgId
    /// Клиент профиля.
    let clientId: ClientId
}

/// Выбор профиля на устройстве в [defaults], как `selectedProfile.ts` веба.
struct ProfileStore {
    let defaults: UserDefaults

    /// Ключ выбранного профиля.
    private let key = "profile"

    /// Сохранённый выбор или `nil`, если его нет или он испорчен.
    func stored() -> ProfileKey? {
        defaults.data(forKey: key).flatMap { try? JSONDecoder().decode(ProfileKey.self, from: $0) }
    }

    /// Запоминает выбор профиля [profile].
    func store(_ profile: ProfileKey) {
        defaults.set(try? JSONEncoder().encode(profile), forKey: key)
    }
}

/// Профиль [selection] из [profiles], если он ещё подключён, иначе первый; `nil` — профилей нет.
func selectedProfile(_ profiles: [ClientAppProfileSchema], selection: ProfileKey?) -> ClientAppProfileSchema? {
    profiles.first { $0.orgId == selection?.orgId && $0.clientId == selection?.clientId } ?? profiles.first
}
