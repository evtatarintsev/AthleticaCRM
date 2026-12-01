package org.athletica.mobile.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.athletica.mobile.api.ApiError
import org.athletica.mobile.api.ClientApi
import org.athletica.mobile.resources.Res
import org.athletica.mobile.resources.signIn_byCall
import org.athletica.mobile.resources.signIn_byTelegram
import org.athletica.mobile.resources.signIn_callAgain
import org.athletica.mobile.resources.signIn_callDial
import org.athletica.mobile.resources.signIn_callExpired
import org.athletica.mobile.resources.signIn_callHint
import org.athletica.mobile.resources.signIn_callTitle
import org.athletica.mobile.resources.signIn_callWaiting
import org.athletica.mobile.resources.signIn_changePhone
import org.athletica.mobile.resources.signIn_codeLabel
import org.athletica.mobile.resources.signIn_codeSent
import org.athletica.mobile.resources.signIn_codeTitle
import org.athletica.mobile.resources.signIn_login
import org.athletica.mobile.resources.signIn_phoneHint
import org.athletica.mobile.resources.signIn_phoneLabel
import org.athletica.mobile.resources.signIn_phoneTitle
import org.athletica.mobile.resources.signIn_resend
import org.athletica.mobile.resources.signIn_retryIn
import org.athletica.mobile.resources.signIn_termsAccept
import org.athletica.mobile.resources.signIn_termsText
import org.athletica.mobile.resources.signIn_termsTitle
import org.jetbrains.compose.resources.stringResource

/** Как часто экран звонка спрашивает сервер о входе, мс. */
private const val POLL_MS = 2_500L

/**
 * Начатое подтверждение номера [phone]: [termsVersion] — версия условий для повтора входа,
 * [retryAfterSeconds] и [issue] — отсчёт до повтора с номером запроса, [callPhone] — номер для звонка
 * (`null` — код в Telegram). [terms] — сервер попросил принять условия.
 */
private data class Step(
    val phone: String,
    val termsVersion: String,
    val retryAfterSeconds: Long,
    val issue: Int,
    val callPhone: String?,
    val terms: Boolean = false,
)

/** Сообщение под формой входа. */
private sealed interface Notice {
    /** Ошибка API [error]. */
    data class Failed(val error: ApiError) : Notice

    /** Звонок не запущен из-за лимита частоты: повторить через [seconds]. */
    data class RetryIn(val seconds: Long) : Notice

    /** Время на звонок вышло. */
    data object CallExpired : Notice
}

/**
 * Вход по номеру через [api]: подтверждением звонком (основной способ) или кодом в Telegram. На экране
 * звонка номер открывается в системном наборе, а сервер опрашивается раз в [POLL_MS], пока звонка нет;
 * опрос живёт, пока открыт экран звонка. Условия показываются, только если сервер ответил
 * `CLIENT_APP_TERMS_REQUIRED`: тогда вход повторяется с принятой версией. [onSignedIn] — сеанс сохранён.
 */
@Composable
fun SignInScreen(api: ClientApi, onSignedIn: () -> Unit) {
    var step by remember { mutableStateOf<Step?>(null) }
    var phone by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var notice by remember { mutableStateOf<Notice?>(null) }
    var waiting by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun next(
        target: String,
        termsVersion: String,
        retryAfterSeconds: Long,
        callPhone: String?,
    ) {
        step = Step(target, termsVersion, retryAfterSeconds, (step?.issue ?: 0) + 1, callPhone)
    }

    fun requestCode(target: String) {
        scope.launch {
            busy = true
            notice = null
            try {
                val response = api.requestCode(target)
                code = ""
                waiting = false
                next(target, response.termsVersion, response.retryAfterSeconds, null)
            } catch (e: ApiError) {
                notice = Notice.Failed(e)
            }
            busy = false
        }
    }

    fun requestCall(target: String) {
        scope.launch {
            busy = true
            notice = null
            try {
                val response = api.requestCall(target)
                val callPhone = response.callPhone
                if (callPhone == null) {
                    notice = Notice.RetryIn(response.retryAfterSeconds)
                } else {
                    waiting = true
                    next(target, response.termsVersion, response.retryAfterSeconds, callPhone)
                }
            } catch (e: ApiError) {
                notice = Notice.Failed(e)
            }
            busy = false
        }
    }

    /** Итог входа [result] шага [current]: условия, ожидание звонка или ошибка. */
    fun finished(current: Step, result: ApiError?) {
        val errorCode = (result as? ApiError.Business)?.code
        when {
            result == null -> onSignedIn()
            errorCode == "CLIENT_APP_TERMS_REQUIRED" -> {
                waiting = false
                step = current.copy(terms = true)
            }
            current.callPhone != null && errorCode == "CLIENT_APP_CODE_EXPIRED" -> {
                waiting = false
                step = current.copy(terms = false)
                notice = Notice.CallExpired
            }
            else -> {
                waiting = false
                step = current.copy(terms = false)
                notice = Notice.Failed(result)
            }
        }
    }

    fun login(current: Step, acceptedTermsVersion: String?) {
        scope.launch {
            busy = true
            notice = null
            val result = loginError { api.login(current.phone, if (current.callPhone == null) code else null, acceptedTermsVersion) }
            busy = false
            if (current.callPhone != null && result.pending()) {
                waiting = true
                step = current.copy(terms = false)
            } else {
                finished(current, result)
            }
        }
    }

    val current = step
    if (current?.callPhone != null && waiting && !current.terms) {
        LaunchedEffect(current.issue) {
            while (true) {
                delay(POLL_MS)
                val result = loginError { api.login(current.phone, null, null) }
                if (!result.pending()) {
                    finished(current, result)
                    return@LaunchedEffect
                }
            }
        }
    }

    val messages: @Composable () -> Unit = {
        when (val shown = notice) {
            is Notice.Failed -> ErrorText(shown.error)
            is Notice.RetryIn -> Text(stringResource(Res.string.signIn_retryIn, duration(shown.seconds)), color = MaterialTheme.colorScheme.error)
            Notice.CallExpired -> Text(stringResource(Res.string.signIn_callExpired), color = MaterialTheme.colorScheme.error)
            null -> Unit
        }
    }
    val changePhone: @Composable () -> Unit = {
        TextButton(onClick = {
            notice = null
            waiting = false
            step = null
        }) { Text(stringResource(Res.string.signIn_changePhone)) }
    }

    Column(Modifier.fillMaxWidth().padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        when {
            current == null -> {
                Text(stringResource(Res.string.signIn_phoneTitle), style = MaterialTheme.typography.headlineSmall)
                Text(stringResource(Res.string.signIn_phoneHint))
                OutlinedTextField(
                    value = phone,
                    onValueChange = { phone = it },
                    label = { Text(stringResource(Res.string.signIn_phoneLabel)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                messages()
                Button(onClick = { requestCall(phone) }, enabled = !busy && phone.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(Res.string.signIn_byCall))
                }
                OutlinedButton(onClick = { requestCode(phone) }, enabled = !busy && phone.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(Res.string.signIn_byTelegram))
                }
            }
            current.terms -> {
                Text(stringResource(Res.string.signIn_termsTitle), style = MaterialTheme.typography.headlineSmall)
                Text(stringResource(Res.string.signIn_termsText))
                messages()
                Button(onClick = { login(current, current.termsVersion) }, enabled = !busy, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(Res.string.signIn_termsAccept))
                }
            }
            current.callPhone != null -> {
                val uriHandler = LocalUriHandler.current
                val number = formatPhone(current.callPhone)
                Text(stringResource(Res.string.signIn_callTitle), style = MaterialTheme.typography.headlineSmall)
                Text(stringResource(Res.string.signIn_callHint, current.phone))
                Button(onClick = { uriHandler.openUri("tel:+${current.callPhone}") }, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(Res.string.signIn_callDial, number))
                }
                if (waiting) {
                    Text(stringResource(Res.string.signIn_callWaiting), style = MaterialTheme.typography.bodyMedium)
                }
                messages()
                Retry(current) {
                    OutlinedButton(onClick = { requestCall(current.phone) }, enabled = !busy) {
                        Text(stringResource(Res.string.signIn_callAgain))
                    }
                    OutlinedButton(onClick = { requestCode(current.phone) }, enabled = !busy) { Text(stringResource(Res.string.signIn_byTelegram)) }
                }
                changePhone()
            }
            else -> {
                Text(stringResource(Res.string.signIn_codeTitle), style = MaterialTheme.typography.headlineSmall)
                Text(stringResource(Res.string.signIn_codeSent, current.phone))
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it.filter(Char::isDigit).take(6) },
                    label = { Text(stringResource(Res.string.signIn_codeLabel)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                messages()
                Button(onClick = { login(current, null) }, enabled = !busy && code.isNotEmpty(), modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(Res.string.signIn_login))
                }
                Retry(current) {
                    OutlinedButton(onClick = { requestCode(current.phone) }, enabled = !busy) { Text(stringResource(Res.string.signIn_resend)) }
                    OutlinedButton(onClick = { requestCall(current.phone) }, enabled = !busy) {
                        Text(stringResource(Res.string.signIn_byCall))
                    }
                }
                changePhone()
            }
        }
    }
}

/** Ошибка, после которой опрос входа звонком продолжается: звонка ещё нет или нет связи. */
private fun ApiError?.pending(): Boolean = this is ApiError.Unavailable || (this is ApiError.Business && code == "CLIENT_APP_CALL_PENDING")

/** Ошибка входа [login] или `null`, если вход удался. */
private suspend fun loginError(login: suspend () -> Unit): ApiError? =
    try {
        login()
        null
    } catch (e: ApiError) {
        e
    }

/** Время `м:сс` из [seconds]. */
private fun duration(seconds: Long): String = "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"

/** Номер из цифр [digits] с кодом страны для показа: `+7 800 500-82-75`; другой формат — `+` и цифры. */
internal fun formatPhone(digits: String): String = Regex("^7(\\d{3})(\\d{3})(\\d{2})(\\d{2})$").matchEntire(digits)?.destructured?.let { (a, b, c, d) -> "+7 $a $b-$c-$d" } ?: "+$digits"

/**
 * Повторный запрос шага [step]: отсчёт до повтора, затем кнопки [actions] — повтор этим же способом
 * и переход к другому. Новый запрос перезапускает отсчёт.
 */
@Composable
private fun Retry(step: Step, actions: @Composable () -> Unit) {
    var left by remember(step.issue) { mutableStateOf(step.retryAfterSeconds) }
    LaunchedEffect(step.issue) {
        while (left > 0) {
            delay(1_000)
            left--
        }
    }
    if (left > 0) {
        Text(stringResource(Res.string.signIn_retryIn, duration(left)), style = MaterialTheme.typography.bodyMedium)
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { actions() }
}

/** Текст ошибки [error] цветом ошибки. */
@Composable
fun ErrorText(error: ApiError) {
    Text(error.text(), color = MaterialTheme.colorScheme.error)
}
