import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Блок медицинской справки профиля [profile] на главной через [api]: состояние и дата, скачивание документа,
/// пометка «на проверке» и меню загрузки: «Фото» из галереи (уходит JPEG) или «Файл» — изображение или PDF.
/// Организация без справок — блок скрыт.
struct CertificateView: View {
    @State private var model: CertificateModel
    @State private var photosShown = false
    @State private var filesShown = false
    @State private var photo: PhotosPickerItem?

    init(api: any CabinetApi, profile: ClientAppProfileSchema) {
        _model = State(initialValue: CertificateModel(api: api, profile: profile))
    }

    var body: some View {
        LoadedView(state: model.state, retry: { Task { await model.load() } }) { response in
            if let certificate = response.certificate {
                content(certificate)
            }
        }
        .task { await model.load() }
        .photosPicker(isPresented: $photosShown, selection: $photo, matching: .images)
        .fileImporter(isPresented: $filesShown, allowedContentTypes: [.image, .pdf]) { result in
            switch result {
            case .success(let url): upload(fileAt: url)
            case .failure(let error): model.error = error.localizedDescription
            }
        }
        .onChange(of: photo) { _, item in
            if let item {
                photo = nil
                upload(photo: item)
            }
        }
    }

    private func content(_ certificate: MedicalCertificateSchema) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(tr("certificate.title")).font(.headline)
            CertificateState(state: certificate.state)
            if let document = certificate.document, let url = URL(string: document.url) {
                Link(tr("certificate.download"), destination: url).foregroundStyle(Palette.accent)
            }
            if certificate.pendingDocument != nil {
                Text(tr("certificate.pending")).foregroundStyle(Palette.muted)
            }
            Menu {
                Button(tr("certificate.photo"), systemImage: "photo") { photosShown = true }
                Button(tr("certificate.file"), systemImage: "doc") { filesShown = true }
            } label: {
                Text(model.busy ? tr("certificate.uploading") : tr("certificate.upload"))
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.secondary)
            .disabled(model.busy)
            if let error = model.error {
                Text(error).foregroundStyle(Palette.danger)
            }
        }
        .foregroundStyle(Palette.text)
        .card()
    }

    /// Загружает снимок [item] из галереи, перекодированный в JPEG.
    private func upload(photo item: PhotosPickerItem) {
        Task {
            guard let data = try? await item.loadTransferable(type: Data.self),
                let jpeg = UIImage(data: data)?.jpegData(compressionQuality: 0.9)
            else {
                model.error = tr("certificate.unreadable")
                return
            }
            await model.upload(UploadFile(fileName: "certificate.jpg", contentType: "image/jpeg", data: jpeg))
        }
    }

    /// Загружает файл [url] из «Файлов»; доступ к нему — через security-scoped URL.
    private func upload(fileAt url: URL) {
        let scoped = url.startAccessingSecurityScopedResource()
        defer {
            if scoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        if let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size > CertificateModel.maxBytes {
            model.error = tr("certificate.tooLarge")
            return
        }
        guard let data = try? Data(contentsOf: url) else {
            model.error = tr("certificate.unreadable")
            return
        }
        let type = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType ?? "application/octet-stream"
        Task { await model.upload(UploadFile(fileName: url.lastPathComponent, contentType: type, data: data)) }
    }
}

/// Состояние справки [state] с датой.
private struct CertificateState: View {
    let state: MedicalCertificateStateSchema

    var body: some View {
        switch state {
        case .missing:
            Text(tr("certificate.missing")).foregroundStyle(Palette.muted)
        case .valid(let valid):
            VStack(alignment: .leading, spacing: 4) {
                Text(tr("certificate.validUntil", fullDate(valid.until)))
                if valid.expiringSoon {
                    Text(tr("certificate.expiringSoon")).foregroundStyle(Palette.warningText)
                }
            }
        case .expired(let expired):
            Text(tr("certificate.expiredSince", fullDate(expired.until))).foregroundStyle(Palette.danger)
        }
    }

    /// Дата с годом: «20 ноября 2026».
    private func fullDate(_ date: LocalDate) -> String {
        date.format("dMMMMy", locale: uiLocale)
    }
}
