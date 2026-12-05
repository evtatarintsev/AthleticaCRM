import Foundation
import Testing

@testable import Cabinet

struct SessionStoreTests {
    let tokens = Tokens(accessToken: "a1", refreshToken: "r1")

    /// Пустые настройки, свои для теста.
    func defaults() -> UserDefaults {
        let name = "test-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        defaults.removePersistentDomain(forName: name)
        return defaults
    }

    @Test func `в памяти — сохранение, чтение и удаление`() {
        let store = InMemorySessionStore()
        #expect(store.load() == nil)

        store.save(tokens)
        #expect(store.load() == tokens)

        store.clear()
        #expect(store.load() == nil)
    }

    @Test func `первый запуск после установки удаляет сеанс, следующий — нет`() {
        let store = InMemorySessionStore(tokens)
        let defaults = defaults()

        clearSessionOnFirstLaunch(store, defaults: defaults)
        #expect(store.load() == nil)

        store.save(tokens)
        clearSessionOnFirstLaunch(store, defaults: defaults)
        #expect(store.load() == tokens)
    }

    @Test func `выбранный профиль запоминается, испорченная запись — нет выбора`() {
        let defaults = defaults()
        let store = ProfileStore(defaults: defaults)
        #expect(store.stored() == nil)

        let key = ProfileKey(orgId: OrgId("o2"), clientId: ClientId("c2"))
        store.store(key)
        #expect(store.stored() == key)

        defaults.set(Data("x".utf8), forKey: "profile")
        #expect(store.stored() == nil)
    }

    @Test func `выбор профиля — сохранённый, если он ещё есть, иначе первый`() {
        let profiles = [
            ClientAppProfileSchema(orgId: OrgId("o1"), orgName: "A", clientId: ClientId("c1"), clientName: "Миша"),
            ClientAppProfileSchema(orgId: OrgId("o2"), orgName: "B", clientId: ClientId("c2"), clientName: "Маша"),
        ]

        #expect(
            selectedProfile(profiles, selection: ProfileKey(orgId: OrgId("o2"), clientId: ClientId("c2")))
                == profiles[1])
        #expect(
            selectedProfile(profiles, selection: ProfileKey(orgId: OrgId("o9"), clientId: ClientId("c9")))
                == profiles[0])
        #expect(selectedProfile(profiles, selection: nil) == profiles[0])
        #expect(selectedProfile([], selection: nil) == nil)
    }
}
