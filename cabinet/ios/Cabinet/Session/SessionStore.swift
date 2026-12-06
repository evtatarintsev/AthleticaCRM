import Foundation
import Security
import os

/// Пара токенов мобильного входа.
struct Tokens: Codable, Hashable, Sendable {
    /// Токен доступа, уходит в `Authorization: Bearer`.
    let accessToken: String
    /// Токен продления сеанса для `mobile/refresh`.
    let refreshToken: String
}

/// Сеанс на устройстве. Нечитаемая запись считается отсутствием сеанса.
protocol SessionStore: Sendable {
    /// Токены сеанса или `nil`, если не вошли.
    func load() -> Tokens?

    /// Сохраняет токены [tokens] нового или продлённого сеанса.
    func save(_ tokens: Tokens)

    /// Удаляет сеанс с устройства.
    func clear()
}

/// Сеанс в Keychain: одна запись `kSecClassGenericPassword`, доступная после первой разблокировки
/// и только на этом устройстве — не попадает в резервную копию и на другой телефон.
struct KeychainSessionStore: SessionStore {
    /// Сервис записи в Keychain.
    let service: String

    init(service: String = "org.athletica.cabinet.session") {
        self.service = service
    }

    /// Запрос, находящий запись сеанса.
    private var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service]
    }

    func load() -> Tokens? {
        var request = query
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        guard SecItemCopyMatching(request as CFDictionary, &item) == errSecSuccess, let data = item as? Data else {
            return nil
        }
        return try? JSONDecoder().decode(Tokens.self, from: data)
    }

    func save(_ tokens: Tokens) {
        guard let data = try? JSONEncoder().encode(tokens) else {
            return
        }
        let attributes: [String: Any] = [
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        if SecItemUpdate(query as CFDictionary, attributes as CFDictionary) == errSecItemNotFound {
            SecItemAdd(query.merging(attributes) { $1 } as CFDictionary, nil)
        }
    }

    func clear() {
        SecItemDelete(query as CFDictionary)
    }
}

/// Сеанс в памяти — для тестов.
final class InMemorySessionStore: SessionStore {
    private let tokens: OSAllocatedUnfairLock<Tokens?>

    init(_ tokens: Tokens? = nil) {
        self.tokens = OSAllocatedUnfairLock(initialState: tokens)
    }

    func load() -> Tokens? {
        tokens.withLock { $0 }
    }

    func save(_ tokens: Tokens) {
        self.tokens.withLock { $0 = tokens }
    }

    func clear() {
        tokens.withLock { $0 = nil }
    }
}

/// Удаляет сеанс [store] при первом запуске после установки: Keychain переживает удаление приложения,
/// и без этого переустановка «вспомнила» бы вход. Признак установки — флаг в [defaults].
func clearSessionOnFirstLaunch(_ store: any SessionStore, defaults: UserDefaults) {
    let key = "installed"
    guard !defaults.bool(forKey: key) else {
        return
    }
    store.clear()
    defaults.set(true, forKey: key)
}
