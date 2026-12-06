import Foundation

/// Модель блока медицинской справки профиля [profile]: состояние справки и загрузка файла через [api].
/// Порт `medicalCertificate/MedicalCertificate.tsx` веба.
@MainActor
@Observable
final class CertificateModel {
    /// Наибольший размер файла справки, как на сервере: 10 МБ.
    static let maxBytes = 10 * 1024 * 1024

    private let api: any CabinetApi
    private let profile: ClientAppProfileSchema
    /// Справка; `certificate == nil` — организация справки не ведёт, блок скрыт.
    private(set) var state = Loaded<ClientAppMedicalCertificateResponse>.loading
    /// Идёт загрузка файла.
    private(set) var busy = false
    /// Ошибка последней загрузки.
    var error: String?

    /// Модель над [api] для профиля [profile].
    init(api: any CabinetApi, profile: ClientAppProfileSchema) {
        self.api = api
        self.profile = profile
    }

    /// Загружает состояние справки с индикатором. Отменённая загрузка состояние не трогает.
    func load() async {
        state = .loading
        let loaded = await fetched()
        if !Task.isCancelled {
            state = loaded
        }
    }

    /// Отправляет файл [file] на проверку и перечитывает справку; больше 10 МБ — ошибка без запроса.
    func upload(_ file: UploadFile) async {
        error = nil
        guard file.data.count <= Self.maxBytes else {
            error = tr("certificate.tooLarge")
            return
        }
        busy = true
        switch await api.medicalCertificateUpload(orgId: profile.orgId, clientId: profile.clientId, file: file) {
        case .success: state = await fetched()
        case .failure(let failure): error = failure.text
        }
        busy = false
    }

    private func fetched() async -> Loaded<ClientAppMedicalCertificateResponse> {
        switch await api.medicalCertificate(orgId: profile.orgId, clientId: profile.clientId) {
        case .success(let response): .ready(response)
        case .failure(let error): .failed(message: error.text)
        }
    }
}
