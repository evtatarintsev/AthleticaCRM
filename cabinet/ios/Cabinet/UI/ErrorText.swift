import Foundation

extension ApiError {
    /// Текст ошибки для показа человеку, как `api/errorText.ts` веба: бизнес-ошибку сервер уже перевёл.
    var text: String {
        switch self {
        case .business(_, _, let message): message
        case .unauthenticated, .unavailable: tr("error.unavailable")
        case .contract: tr("error.contract")
        }
    }
}
