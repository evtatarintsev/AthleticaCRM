package org.athletica.cabinet.signin

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppLoginRequest
import org.athletica.cabinet.api.generated.ClientAppRequestCallRequest
import org.athletica.cabinet.api.generated.ClientAppRequestCodeRequest
import org.athletica.cabinet.session.Tokens

/**
 * Начатое подтверждение номера [phone]: [termsVersion] — текущая версия условий, [retryAt] — когда
 * (мс часов [SignInViewModel]) можно запросить новый код или звонок, [callPhone] — номер для звонка
 * (`null` — код в Telegram), [callSecret] — секрет попытки звонка: сервер входит по звонку только с ним.
 */
data class Verification(
    val phone: String,
    val termsVersion: String,
    val retryAt: Long,
    val callPhone: String?,
    val callSecret: String? = null,
)

/** Шаг входа: номер, ввод кода, ожидание звонка или принятие условий перед повтором входа. */
sealed interface Step {
    /** Ввод номера. */
    data object Phone : Step

    /** Ввод кода из Telegram. */
    data class Code(
        val verification: Verification,
    ) : Step

    /** Ожидание звонка на номер [Verification.callPhone]. */
    data class Call(
        val verification: Verification,
    ) : Step

    /** Принятие условий; [policy] — открыт текст политики. */
    data class Terms(
        val verification: Verification,
        val policy: Boolean = false,
    ) : Step
}

/** Ошибка шага входа. */
sealed interface SignInError {
    /** Ошибка API [error]. */
    data class Api(
        val error: ApiError,
    ) : SignInError

    /** Звонок можно запросить снова через [seconds] секунд. */
    data class RetryIn(
        val seconds: Long,
    ) : SignInError

    /** Время ожидания звонка вышло. */
    data object CallExpired : SignInError
}

/**
 * Состояние входа: шаг [step], введённые [phone] и [code], ошибка [error], [busy] — идёт запрос,
 * [waiting] — ждём звонка и опрашиваем сервер.
 */
data class SignInState(
    val step: Step = Step.Phone,
    val phone: String = "",
    val code: String = "",
    val error: SignInError? = null,
    val busy: Boolean = false,
    val waiting: Boolean = false,
)

/**
 * Вход по номеру через [api], как `signIn/SignIn.tsx` веба: звонком (основной способ) или кодом в
 * Telegram. На шаге звонка сервер опрашивается раз в [POLL_MS], пока шаг открыт; смена способа,
 * номера или уход с экрана опрос останавливают. Условия показываются, только если сервер ответил
 * `CLIENT_APP_TERMS_REQUIRED`. Токены входа передаются в [signIn]; [now] — часы в миллисекундах.
 */
class SignInViewModel(
    private val api: CabinetApi,
    private val signIn: suspend (Tokens) -> Unit,
    private val now: () -> Long = System::currentTimeMillis,
) : ViewModel() {
    private val mutable = MutableStateFlow(SignInState())

    /** Текущее состояние входа. */
    val state: StateFlow<SignInState> = mutable

    private var polling: Job? = null

    /** Человек ввёл номер [phone]. */
    fun phone(phone: String) = mutable.update { it.copy(phone = phone) }

    /** Человек ввёл код [code]. */
    fun code(code: String) = mutable.update { it.copy(code = code) }

    /** Возврат к вводу номера. */
    fun changePhone() = move(Step.Phone, waiting = false, error = null)

    /** Открывает ([open]) или закрывает текст политики на шаге условий. */
    fun policy(open: Boolean) {
        val step = mutable.value.step as? Step.Terms ?: return
        mutable.update { it.copy(step = step.copy(policy = open)) }
    }

    /** Запрашивает код в Telegram на номер [target]; лимит частоты — ошибка с временем до повтора. */
    fun requestCode(target: String = mutable.value.phone) =
        launchBusy {
            when (val result = api.requestCode(ClientAppRequestCodeRequest(target))) {
                is ApiResult.Failure -> mutable.update { it.copy(error = SignInError.Api(result.error)) }
                is ApiResult.Success -> {
                    val issue = result.value
                    if (!issue.sent) {
                        mutable.update { it.copy(error = SignInError.RetryIn(issue.retryAfterSeconds)) }
                    } else {
                        mutable.update { it.copy(code = "") }
                        val v = Verification(target, issue.termsVersion, now() + issue.retryAfterSeconds * 1000, null)
                        move(Step.Code(v), waiting = false, error = null)
                    }
                }
            }
        }

    /** Запрашивает звонок для номера [target]; лимит частоты — ошибка с временем до повтора. */
    fun requestCall(target: String = mutable.value.phone) =
        launchBusy {
            when (val result = api.requestCall(ClientAppRequestCallRequest(target))) {
                is ApiResult.Failure -> mutable.update { it.copy(error = SignInError.Api(result.error)) }
                is ApiResult.Success -> {
                    val call = result.value
                    val callPhone = call.callPhone
                    if (callPhone == null) {
                        mutable.update { it.copy(error = SignInError.RetryIn(call.retryAfterSeconds)) }
                    } else {
                        val v = Verification(target, call.termsVersion, now() + call.retryAfterSeconds * 1000, callPhone, call.callSecret)
                        move(Step.Call(v), waiting = true, error = null)
                    }
                }
            }
        }

    /** Входит с введённым кодом или по звонку; на шаге условий — с принятой версией условий. */
    fun login() {
        when (val step = mutable.value.step) {
            is Step.Code -> launchBusy { login(step.verification, null, quiet = false) }
            is Step.Terms -> launchBusy { login(step.verification, step.verification.termsVersion, quiet = false) }
            Step.Phone, is Step.Call -> Unit
        }
    }

    /**
     * Входит номером [current] — с кодом формы или по звонку; [acceptedTermsVersion] — принятая версия
     * условий. Пока звонка нет, [quiet] — повторный опрос без ошибки на экране.
     */
    private suspend fun login(
        current: Verification,
        acceptedTermsVersion: String?,
        quiet: Boolean,
    ) {
        if (!quiet) {
            mutable.update { it.copy(error = null) }
        }
        val byCall = current.callPhone != null
        val request =
            ClientAppLoginRequest(
                current.phone,
                if (byCall) null else mutable.value.code,
                acceptedTermsVersion,
                current.callSecret,
            )
        val result = api.mobileLogin(request)
        if (result is ApiResult.Success) {
            polling?.cancel()
            signIn(Tokens(result.value.accessToken, result.value.refreshToken))
            return
        }
        val error = (result as ApiResult.Failure).error
        val errorCode = (error as? ApiError.Business)?.code
        when {
            errorCode == "CLIENT_APP_TERMS_REQUIRED" -> move(Step.Terms(current), waiting = false, error = null)
            byCall && (errorCode == "CLIENT_APP_CALL_PENDING" || error == ApiError.Unavailable) ->
                move(Step.Call(current), waiting = true, error = mutable.value.error)
            else -> {
                val step =
                    if (errorCode == null) {
                        mutable.value.step
                    } else if (byCall) {
                        Step.Call(current)
                    } else {
                        Step.Code(current)
                    }
                val shown = if (byCall && errorCode == "CLIENT_APP_CODE_EXPIRED") SignInError.CallExpired else SignInError.Api(error)
                move(step, waiting = false, error = shown)
            }
        }
    }

    /** Переходит на шаг [step]; опрос звонка идёт, только пока шаг — звонок и [waiting]. */
    private fun move(
        step: Step,
        waiting: Boolean,
        error: SignInError?,
    ) {
        val keepPolling = step is Step.Call && waiting && polling?.isActive == true && mutable.value.step == step
        mutable.update { it.copy(step = step, waiting = waiting, error = error) }
        if (!keepPolling) {
            polling?.cancel()
            polling = null
        }
        if (step is Step.Call && waiting && polling == null) {
            polling =
                viewModelScope.launch {
                    while (true) {
                        delay(POLL_MS)
                        val current = mutable.value.step as? Step.Call ?: break
                        login(current.verification, null, quiet = true)
                    }
                }
        }
    }

    /** Запускает запрос [block], пока он идёт — [SignInState.busy]. */
    private fun launchBusy(block: suspend () -> Unit) {
        viewModelScope.launch {
            mutable.update { it.copy(busy = true, error = null) }
            try {
                block()
            } finally {
                mutable.update { it.copy(busy = false) }
            }
        }
    }

    companion object {
        /** Как часто шаг звонка спрашивает сервер о входе. */
        const val POLL_MS = 2_500L
    }
}
