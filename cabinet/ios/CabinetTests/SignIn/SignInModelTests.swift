import Foundation
import Testing

@testable import Cabinet

/// Модель входа на подменном API — повторяет `SignInViewModelTest` Android.
@MainActor
struct SignInModelTests {
    let api = FakeCabinetApi()
    /// Сколько раз опрос дождался паузы.
    let ticks = Ticks()
    /// Полученные токены входа.
    let signedIn = SignedIn()

    /// Модель над `api`; [onTick] вызывается на каждой паузе опроса с её номером.
    func model(onTick: @escaping (Int) async throws -> Void = { _ in }) -> SignInModel {
        SignInModel(
            api: api,
            onSignedIn: { [signedIn] in signedIn.tokens.append($0) },
            sleep: { [ticks] _ in
                ticks.count += 1
                try await onTick(ticks.count)
            }
        )
    }

    /// Модель уже на шаге звонка.
    func onCallStep(onTick: @escaping (Int) async throws -> Void = { _ in }) async -> SignInModel {
        let model = model(onTick: onTick)
        model.phone = "79001234567"
        await model.requestCall()
        #expect(model.step == .call(callVerification(model)))
        return model
    }

    private func callVerification(_ model: SignInModel) -> Verification {
        guard case .call(let verification) = model.step else {
            Issue.record("не шаг звонка: \(model.step)")
            return Verification(phone: "", termsVersion: "", retryAt: .now, callPhone: nil, callSecret: nil)
        }
        return verification
    }

    @Test("звонок прошёл на третьей проверке — сеанс открыт, опрос закончен")
    func pollingSignsIn() async {
        let model = await onCallStep { [api] tick in
            if tick == 3 {
                await api.respond(login: .success(ClientAppTokensResponse(accessToken: "a", refreshToken: "r")))
            }
        }

        await model.pollCall()

        #expect(await api.logins.count == 3)
        #expect(await api.logins.first == ClientAppLoginRequest(phone: "79001234567", callSecret: "secret-1"))
        #expect(signedIn.tokens == [ClientAppTokensResponse(accessToken: "a", refreshToken: "r")])
    }

    @Test("смена способа на Telegram останавливает опрос")
    func switchingToTelegramStopsPolling() async {
        var model: SignInModel?
        model = await onCallStep { tick in
            if tick == 2 {
                await model?.requestCode()
            }
        }

        await model?.pollCall()

        #expect(await api.logins.count == 1)
        if case .code = model?.step {
        } else {
            Issue.record("не шаг кода: \(String(describing: model?.step))")
        }
    }

    @Test("отмена задачи (уход с шага) останавливает опрос")
    func cancellationStopsPolling() async {
        let model = await onCallStep { tick in
            if tick == 2 {
                throw CancellationError()
            }
        }

        await model.pollCall()

        #expect(await api.logins.count == 1)
        #expect(signedIn.tokens.isEmpty)
    }

    @Test("отказ входа, пришедший после «Изменить номер», не возвращает на шаг звонка")
    func staleLoginKeepsStep() async {
        let model = await onCallStep()
        await api.whileLoggingIn { await model.changePhone() }

        await model.pollCall()

        #expect(await api.logins.count == 1)
        #expect(model.step == .phone)
        #expect(model.waiting == false)
    }

    @Test("ошибка сервера показывает его сообщение")
    func serverErrorShowsMessage() async {
        let error = ApiError.business(status: 400, code: "INVALID_PHONE", message: "Неверный номер")
        await api.respond(call: .failure(error))
        let model = model()
        model.phone = "1"

        await model.requestCall()

        #expect(model.step == .phone)
        #expect(model.error == .api(error))
        #expect(model.error?.text == "Неверный номер")
    }

    @Test("лимит на код в Telegram — время до повтора без перехода к вводу кода")
    func codeRateLimitStaysOnPhone() async {
        await api.respond(
            code: .success(ClientAppRequestCodeResponse(sent: false, retryAfterSeconds: 1800, termsVersion: "v1")))
        let model = model()
        model.phone = "79001234567"

        await model.requestCode()

        #expect(model.step == .phone)
        #expect(model.error == .retryIn(seconds: 1800))
    }

    @Test("номер в подсказке — из цифр ввода с правилом 8 → 7, нецифры отбрасываются")
    func phoneDigitsRule() {
        #expect(formatPhone(phoneDigits("8 (963) 431-46-76")) == "+7 963 431-46-76")
        #expect(formatPhone(phoneDigits("+796 343 14676")) == "+7 963 431-46-76")
        #expect(formatPhone(phoneDigits("+44 20 7946 0958")) == "+442079460958")
    }
}

/// Счётчик пауз опроса.
@MainActor
final class Ticks {
    var count = 0
}

/// Токены, переданные в `onSignedIn`.
@MainActor
final class SignedIn {
    var tokens: [ClientAppTokensResponse] = []
}
