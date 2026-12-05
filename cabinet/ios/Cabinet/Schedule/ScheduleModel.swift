import Foundation

/// Модель раздела «Расписание» профиля [profile]: неделя со сдвигом стрелками и «Не придём» / отмена
/// предупреждения через [api]. Порт `schedule/Schedule.tsx` веба.
@MainActor
@Observable
final class ScheduleModel {
    private let api: any CabinetApi
    private let profile: ClientAppProfileSchema
    /// День недели, которую показать; `nil` — текущая неделя по мнению сервера.
    private(set) var weekOf: LocalDate?
    /// Неделя расписания.
    private(set) var state = Loaded<ClientAppScheduleResponse>.loading
    /// Идёт «Не придём» или отмена: кнопки выключены, пока не придёт обновлённое расписание.
    private(set) var busy = false
    /// Ошибка последнего «Не придём» или отмены.
    private(set) var error: String?

    /// Модель над [api] для профиля [profile]; первой открывается неделя дня [weekOf].
    init(api: any CabinetApi, profile: ClientAppProfileSchema, weekOf: LocalDate? = nil) {
        self.api = api
        self.profile = profile
        self.weekOf = weekOf
    }

    /// Загружает неделю `weekOf` заново, с индикатором загрузки. Отменённая загрузка состояние не трогает.
    func load() async {
        state = .loading
        let loaded = await fetched()
        if !Task.isCancelled {
            state = loaded
        }
    }

    /// Переходит на [weeks] недель вперёд (назад — отрицательное) от показанной; без загруженной недели — ничего.
    func shift(weeks: Int) {
        guard case .ready(let week) = state else {
            return
        }
        weekOf = (weekOf ?? week.weekStart).adding(days: 7 * weeks)
    }

    /// «Не придём» на занятие [session].
    func notify(_ session: ClientAppScheduleSessionSchema) async {
        await notice(session, absent: true)
    }

    /// Отменяет предупреждение «Не придём» на занятие [session].
    func cancelNotice(_ session: ClientAppScheduleSessionSchema) async {
        await notice(session, absent: false)
    }

    /// Предупреждение по занятию [session]: [absent] — «Не придём», иначе отмена. Успех перезагружает неделю
    /// без индикатора, ошибка — в `error`.
    private func notice(_ session: ClientAppScheduleSessionSchema, absent: Bool) async {
        busy = true
        error = nil
        let request = ClientAppAbsenceNoticeRequest(
            orgId: profile.orgId, clientId: profile.clientId, sessionId: session.sessionId)
        let result =
            absent ? await api.absenceNoticesCreate(body: request) : await api.absenceNoticesCancel(body: request)
        switch result {
        case .success: state = await fetched()
        case .failure(let failure): error = failure.text
        }
        busy = false
    }

    private func fetched() async -> Loaded<ClientAppScheduleResponse> {
        switch await api.schedule(orgId: profile.orgId, clientId: profile.clientId, weekOf: weekOf) {
        case .success(let week): .ready(week)
        case .failure(let error): .failed(message: error.text)
        }
    }
}
