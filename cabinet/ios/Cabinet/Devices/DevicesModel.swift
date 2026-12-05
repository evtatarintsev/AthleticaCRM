import Foundation
import Observation

/// Действие экрана «Устройства и вход», которое ждёт подтверждения.
enum DevicesConfirm: Hashable, Sendable {
    /// Завершить все другие сеансы.
    case others
    /// Удалить аккаунт.
    case delete
}

/// Сеансы аккаунта через [api], как `devices/Devices.tsx` веба: это устройство отдельно, завершение одного
/// сеанса без подтверждения, всех других — после `confirm = .others`, удаление аккаунта — после
/// `confirm = .delete`; после удаления [onDeleted] убирает сеанс с устройства.
@MainActor
@Observable
final class DevicesModel {
    /// Сеансы и номер входа.
    private(set) var state = Loaded<ClientAppSessionsResponse>.loading
    /// Действие, ждущее подтверждения.
    var confirm: DevicesConfirm?
    /// Идёт действие.
    private(set) var busy = false
    /// Ошибка последнего действия.
    private(set) var error: String?

    @ObservationIgnored private let api: any CabinetApi
    @ObservationIgnored private let onDeleted: () async -> Void

    init(api: any CabinetApi, onDeleted: @escaping () async -> Void) {
        self.api = api
        self.onDeleted = onDeleted
    }

    /// Загружает сеансы; прежний список виден, пока идёт запрос.
    func load() async {
        switch await api.sessions() {
        case .success(let sessions): state = .ready(sessions)
        case .failure(let error): state = .failed(message: error.text)
        }
    }

    /// Повтор загрузки после ошибки.
    func retry() async {
        state = .loading
        await load()
    }

    /// Завершает сеанс [id] без подтверждения.
    func terminate(_ id: ClientAppSessionId) async {
        if await run({ await $0.sessionsTerminate(body: ClientAppTerminateSessionRequest(sessionId: id)) }) {
            await load()
        }
    }

    /// Завершает все другие сеансы; вызывается из подтверждения.
    func terminateOthers() async {
        if await run({ await $0.sessionsTerminateOthers() }) {
            await load()
        }
    }

    /// Удаляет аккаунт и сеанс на устройстве; вызывается из подтверждения.
    func deleteAccount() async {
        if await run({ await $0.accountDelete() }) {
            await onDeleted()
        }
    }

    /// Выполняет [action]; `true` — успех, иначе показывает ошибку.
    private func run(_ action: (any CabinetApi) async -> ApiResult<Void>) async -> Bool {
        busy = true
        error = nil
        let result = await action(api)
        busy = false
        confirm = nil
        switch result {
        case .success: return true
        case .failure(let failure):
            error = failure.text
            return false
        }
    }
}

extension ClientAppSessionSchema {
    /// Браузер и система: «Safari · iOS»; `nil` — не распознаны.
    var deviceName: String? {
        let name = [browser, os].compactMap { $0 }.joined(separator: " · ")
        return name.isEmpty ? nil : name
    }
}
