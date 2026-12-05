import Foundation
import Testing

@testable import Cabinet

/// Модель справки на подменном транспорте: ограничение размера и загрузка multipart.
@MainActor
struct CertificateModelTests {
    let missing = #"{"certificate":{"state":{"type":"missing"}}}"#
    let pending =
        #"{"certificate":{"state":{"type":"missing"},"pendingDocument":{"id":"0190a000-0000-7000-8000-000000000020","#
        + #""url":"https://files/x.pdf","originalName":"x.pdf","contentType":"application/pdf","sizeBytes":3}}}"#
    let pdf = UploadFile(fileName: "справка.pdf", contentType: "application/pdf", data: Data("%PDF".utf8))

    @Test func uploadShowsPending() async throws {
        let transport = FakeTransport(queue: [(200, missing), (204, ""), (200, pending)])
        let model = CertificateModel(api: testApi(transport), profile: testProfile)
        await model.load()
        await model.upload(pdf)
        #expect(await transport.paths[1].hasSuffix("client-app/medical-certificate/upload"))
        let request = await transport.requests[1]
        #expect(request.value(forHTTPHeaderField: "Content-Type")?.hasPrefix("multipart/form-data") == true)
        let body = String(decoding: try #require(request.httpBody), as: UTF8.self)
        #expect(body.contains("application/pdf"))
        #expect(body.contains("%PDF"))
        guard case .ready(let response) = model.state else {
            Issue.record("нет справки")
            return
        }
        #expect(response.certificate?.pendingDocument != nil)
        #expect(!model.busy)
    }

    @Test func tooLargeIsRejectedWithoutRequest() async {
        let transport = FakeTransport(queue: [(200, missing)])
        let model = CertificateModel(api: testApi(transport), profile: testProfile)
        await model.load()
        let big = Data(count: CertificateModel.maxBytes + 1)
        await model.upload(UploadFile(fileName: "big.jpg", contentType: "image/jpeg", data: big))
        #expect(model.error == tr("certificate.tooLarge"))
        #expect(await transport.requests.count == 1)
    }

    @Test func serverErrorIsShown() async {
        let transport = FakeTransport(queue: [
            (200, missing), (400, #"{"code":"UNSUPPORTED_FILE","message":"Загрузите фото или PDF"}"#),
        ])
        let model = CertificateModel(api: testApi(transport), profile: testProfile)
        await model.load()
        await model.upload(pdf)
        #expect(model.error == "Загрузите фото или PDF")
        #expect(!model.busy)
    }
}
