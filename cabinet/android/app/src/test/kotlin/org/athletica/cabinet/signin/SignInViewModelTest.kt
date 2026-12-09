package org.athletica.cabinet.signin

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppLoginRequest
import org.athletica.cabinet.api.generated.ClientAppRequestCallRequest
import org.athletica.cabinet.api.generated.ClientAppRequestCallResponse
import org.athletica.cabinet.api.generated.ClientAppRequestCodeRequest
import org.athletica.cabinet.api.generated.ClientAppRequestCodeResponse
import org.athletica.cabinet.api.generated.ClientAppTokensResponse
import org.athletica.cabinet.session.Tokens
import java.lang.reflect.Proxy
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

/** Ответ сервера, пока звонка нет. */
private val CALL_PENDING = ApiResult.Failure(ApiError.Business(400, "CLIENT_APP_CALL_PENDING", "Ждём звонка"))

/**
 * Подмена API входа: звонок и код запрашиваются успешно, вход отвечает [login]; прочие операции
 * не нужны входу и падают.
 */
private class FakeApi(
    var login: ApiResult<ClientAppTokensResponse> = CALL_PENDING,
    var call: ApiResult<ClientAppRequestCallResponse> =
        ApiResult.Success(ClientAppRequestCallResponse(true, 60, "78005008275", null, 300, "v1", "secret-1")),
    var code: ClientAppRequestCodeResponse = ClientAppRequestCodeResponse(true, 60, "v1"),
) : CabinetApi by unused() {
    /** Запросы входа. */
    val logins = mutableListOf<ClientAppLoginRequest>()

    override suspend fun requestCall(body: ClientAppRequestCallRequest) = call

    override suspend fun requestCode(body: ClientAppRequestCodeRequest) = ApiResult.Success(code)

    override suspend fun mobileLogin(body: ClientAppLoginRequest): ApiResult<ClientAppTokensResponse> {
        logins += body
        return login
    }
}

/** API, все операции которого падают: подмена переопределяет только нужные. */
private fun unused(): CabinetApi =
    Proxy.newProxyInstance(CabinetApi::class.java.classLoader, arrayOf(CabinetApi::class.java)) { _, method, _ ->
        throw UnsupportedOperationException(method.name)
    } as CabinetApi

@OptIn(ExperimentalCoroutinesApi::class)
class SignInViewModelTest {
    private val dispatcher = StandardTestDispatcher()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private val signedIn = mutableListOf<Tokens>()

    /** Модель входа над [api], уже на шаге звонка. */
    private fun TestScope.onCallStep(api: FakeApi): SignInViewModel {
        val model = SignInViewModel(api, { signedIn += it }, now = { testScheduler.currentTime })
        model.phone("79001234567")
        model.requestCall()
        runCurrent()
        assertIs<Step.Call>(model.state.value.step)
        return model
    }

    @Test
    fun `на шаге звонка вход проверяется раз в 2,5 секунды`() =
        runTest(dispatcher) {
            val api = FakeApi()
            val model = onCallStep(api)

            advanceTimeBy(SignInViewModel.POLL_MS * 3 + 1)
            model.changePhone()

            assertEquals(3, api.logins.size)
            assertEquals(ClientAppLoginRequest("79001234567", null, null, "secret-1"), api.logins.first())
        }

    @Test
    fun `звонок прошёл — сеанс открыт, опрос остановлен`() =
        runTest(dispatcher) {
            val api = FakeApi()
            onCallStep(api)
            api.login = ApiResult.Success(ClientAppTokensResponse("a", "r"))

            advanceTimeBy(SignInViewModel.POLL_MS * 4)

            assertEquals(listOf(Tokens("a", "r")), signedIn)
            assertEquals(1, api.logins.size)
        }

    @Test
    fun `смена способа на Telegram останавливает опрос`() =
        runTest(dispatcher) {
            val api = FakeApi()
            val model = onCallStep(api)
            advanceTimeBy(SignInViewModel.POLL_MS + 1)

            model.requestCode("79001234567")
            runCurrent()
            advanceTimeBy(SignInViewModel.POLL_MS * 4)

            assertIs<Step.Code>(model.state.value.step)
            assertEquals(1, api.logins.size)
        }

    @Test
    fun `уход с шага останавливает опрос`() =
        runTest(dispatcher) {
            val api = FakeApi()
            val model = onCallStep(api)

            model.changePhone()
            advanceTimeBy(SignInViewModel.POLL_MS * 4)

            assertEquals(Step.Phone, model.state.value.step)
            assertEquals(0, api.logins.size)
        }

    @Test
    fun `ошибка сервера показывает его сообщение`() =
        runTest(dispatcher) {
            val error = ApiError.Business(400, "CLIENT_APP_PHONE_INVALID", "Неверный номер")
            val model = SignInViewModel(FakeApi(call = ApiResult.Failure(error)), { signedIn += it })

            model.phone("1")
            model.requestCall()
            runCurrent()

            assertEquals(Step.Phone, model.state.value.step)
            assertEquals(SignInError.Api(error), model.state.value.error)
        }

    @Test
    fun `лимит на код в Telegram — время до повтора без перехода к вводу кода`() =
        runTest(dispatcher) {
            val model = SignInViewModel(FakeApi(code = ClientAppRequestCodeResponse(false, 1800, "v1")), { signedIn += it })

            model.phone("79001234567")
            model.requestCode()
            runCurrent()

            assertEquals(Step.Phone, model.state.value.step)
            assertEquals(SignInError.RetryIn(1800), model.state.value.error)
        }

    @Test
    fun `номер в подсказке — из цифр ввода с правилом 8 → 7`() {
        assertEquals("+7 963 431-46-76", formatPhone(phoneDigits("8 (963) 431-46-76")))
        assertEquals("+7 963 431-46-76", formatPhone(phoneDigits("+796 343 14676")))
    }
}
