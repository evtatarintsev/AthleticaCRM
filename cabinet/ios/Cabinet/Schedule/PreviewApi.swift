#if DEBUG
    import Foundation

    /// Транспорт превью: отвечает заготовленным JSON по пути операции, без сети.
    struct PreviewTransport: ApiTransport {
        /// Ответ на запрос [request]: расписание, справка, успех действий.
        func send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse) {
            let path = request.url!.path()
            let body =
                path.hasSuffix("client-app/schedule")
                ? Self.schedule : path.hasSuffix("client-app/medical-certificate") ? Self.certificate : ""
            let status = body.isEmpty ? 204 : 200
            return (
                Data(body.utf8),
                HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: nil, headerFields: nil)!
            )
        }

        /// Неделя с занятиями во всех состояниях и длинными подписями.
        static let schedule = """
            {"weekStart":"2026-11-16","today":"2026-11-20","sessions":[
            \(session("01", date: "2026-11-17", time: "17:00", status: "COMPLETED")),
            \(session("02", date: "2026-11-20", time: "18:00", moved: #"{"date":"2026-11-19","startTime":"17:00"}"#)),
            \(session("03", date: "2026-11-20", time: "19:30", notified: true)),
            \(session("04", date: "2026-11-22", time: "10:00", status: "CANCELLED"))],
            "next":\(session("02", date: "2026-11-20", time: "18:00"))}
            """

        /// Справка действует, новая на проверке.
        static let certificate = """
            {"certificate":{"state":{"type":"valid","until":"2027-05-20","expiringSoon":true},
            "pendingDocument":{"id":"0190a000-0000-7000-8000-000000000020","url":"https://example.org/x.pdf",
            "originalName":"x.pdf","contentType":"application/pdf","sizeBytes":3}}}
            """

        private static func session(
            _ id: String, date: String, time: String, status: String = "SCHEDULED", moved: String = "null",
            notified: Bool = false
        ) -> String {
            """
            {"sessionId":"0190a000-0000-7000-8000-0000000000\(id)","date":"\(date)","startTime":"\(time)",
            "endTime":"21:00","groupName":"Футбол U-10, старшая подгруппа","hallName":"Большой зал на Ленина",
            "coaches":["Пётр Сидоров","Анна Кузнецова"],"status":"\(status)","movedFrom":\(moved),
            "hasStarted":false,"absenceNoticeAt":\(notified ? "\"2026-11-18T09:15:30Z\"" : "null")}
            """
        }
    }

    /// API кабинета для превью.
    let previewApi: any CabinetApi = URLSessionCabinetApi(
        client: ApiClient(baseURL: URL(string: "https://preview/")!, transport: PreviewTransport()))

    /// Профиль для превью.
    let previewProfile = ClientAppProfileSchema(
        orgId: OrgId("0190a000-0000-7000-8000-000000000001"), orgName: "Клуб «Чемпион»",
        clientId: ClientId("0190a000-0000-7000-8000-000000000002"), clientName: "Мария Иванова")
#endif
