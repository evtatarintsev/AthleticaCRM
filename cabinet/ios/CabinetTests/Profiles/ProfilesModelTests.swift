import Foundation
import Testing

@testable import Cabinet

/// Выбор профиля и приглашения на подменном API — повторяют поведение `profiles/Cabinet.tsx` веба.
@MainActor
struct ProfilesModelTests {
    let api = FakeCabinetApi()
    let store: ProfileStore = {
        let name = "test-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        defaults.removePersistentDomain(forName: name)
        return ProfileStore(defaults: defaults)
    }()
    let anna = ClientAppProfileSchema(
        orgId: OrgId("o1"), orgName: "Волна", clientId: ClientId("c1"), clientName: "Анна")
    let petr = ClientAppProfileSchema(
        orgId: OrgId("o2"), orgName: "Старт", clientId: ClientId("c2"), clientName: "Пётр")

    /// Модель, загрузившая профили [profiles] с [invitations] приглашениями.
    func loaded(_ profiles: [ClientAppProfileSchema], invitations: Int = 0) async -> ProfilesModel {
        await api.respond(
            profiles: .success(ClientAppProfilesResponse(profiles: profiles, newInvitations: invitations)))
        let model = ProfilesModel(api: api, store: store)
        await model.load()
        return model
    }

    /// Профиль разделов на экране [model] или `nil`, если показаны не разделы.
    func shown(_ model: ProfilesModel) -> ClientAppProfileSchema? {
        guard case .sections(_, let profile) = model.screen else {
            return nil
        }
        return profile
    }

    @Test func `без выбора показан первый профиль`() async {
        #expect(shown(await loaded([anna, petr])) == anna)
    }

    @Test func `выбор запоминается и восстанавливается при следующем запуске`() async {
        let model = await loaded([anna, petr])
        model.select(petr)
        #expect(shown(model) == petr)

        #expect(shown(await loaded([anna, petr])) == petr)
    }

    @Test func `отключённый выбранный профиль заменяется первым`() async {
        store.store(ProfileKey(petr))
        #expect(shown(await loaded([anna])) == anna)
    }

    @Test func `без профилей с приглашениями — приглашения без возврата`() async {
        guard case .invitations(canGoBack: false) = await loaded([], invitations: 1).screen else {
            Issue.record("ожидались приглашения без возврата")
            return
        }
    }

    @Test func `без профилей и приглашений — пусто`() async {
        guard case .empty = await loaded([]).screen else {
            Issue.record("ожидался пустой экран")
            return
        }
    }

    @Test func `приглашения из выбора профиля с возвратом, ответ закрывает их и перезагружает профили`() async {
        let model = await loaded([anna], invitations: 1)
        model.connecting = true
        guard case .invitations(canGoBack: true) = model.screen else {
            Issue.record("ожидались приглашения с возвратом")
            return
        }
        let attempt = model.attempt

        model.answered()

        #expect(!model.connecting)
        #expect(model.attempt == attempt + 1)
    }

    @Test func `ошибка загрузки профилей показывает текст`() async {
        await api.respond(profiles: .failure(.business(status: 400, code: "X", message: "Сбой")))
        let model = ProfilesModel(api: api, store: store)
        await model.load()
        guard case .failed(message: "Сбой") = model.screen else {
            Issue.record("ожидалась ошибка")
            return
        }
    }

    @Test func `«Подключить» и «Это не я» отправляют организацию`() async {
        let model = InvitationsModel(api: api)

        #expect(await model.answer(.connect, orgId: OrgId("o1")))
        #expect(await model.answer(.notMe, orgId: OrgId("o2")))

        let answers = await api.answers
        #expect(answers.map(\.0) == ["connect", "notMe"])
        #expect(answers.map(\.1) == [OrgId("o1"), OrgId("o2")])
        #expect(model.error == nil)
    }

    @Test func `отказ сервера в ответе на приглашение показывает его сообщение`() async {
        await api.respond(
            answer: .failure(.business(status: 400, code: "INVITATION_NOT_FOUND", message: "Нет приглашения")))
        let model = InvitationsModel(api: api)

        #expect(await !model.answer(.connect, orgId: OrgId("o1")))
        #expect(model.error == "Нет приглашения")
        #expect(!model.busy)
    }

    @Test func `инициалы — первые буквы двух слов`() {
        #expect(initials("иван  петров сидорович") == "ИП")
        #expect(initials("Анна") == "А")
        #expect(initials("") == "")
    }
}
