package org.athletica.cabinet.signin

import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.delay
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.policy.PolicyScreen
import org.athletica.cabinet.session.Tokens
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.ui.errorText

/** Время «м:сс» из [seconds]. */
fun duration(seconds: Long): String = "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"

/** Номер из цифр [digits] с кодом страны для показа: «+7 800 500-82-75»; другой формат — «+» и цифры. */
fun formatPhone(digits: String): String {
    val match = Regex("^7(\\d{3})(\\d{3})(\\d{2})(\\d{2})$").find(digits) ?: return "+$digits"
    val (a, b, c, d) = match.destructured
    return "+7 $a $b-$c-$d"
}

/** Цифры номера [raw] по правилу сервера: российский номер из 11 цифр с ведущей `8` — с ведущей `7`. */
fun phoneDigits(raw: String): String {
    val digits = raw.filter { it in '0'..'9' }
    return if (digits.length == 11 && digits.startsWith('8')) "7" + digits.drop(1) else digits
}

/** Вход в кабинет по номеру через [api]; [signIn] — открыть сеанс с полученными токенами. */
@Composable
fun SignInScreen(
    api: CabinetApi,
    signIn: suspend (Tokens) -> Unit,
) {
    val model = viewModel { SignInViewModel(api, signIn) }
    val state by model.state.collectAsStateWithLifecycle()
    val step = state.step
    if (step is Step.Terms && step.policy) {
        BackHandler { model.policy(false) }
        PolicyScreen(api, onBack = { model.policy(false) })
        return
    }
    if (step !is Step.Phone) {
        BackHandler { model.changePhone() }
    }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        when (step) {
            Step.Phone -> {
                Text(stringResource(R.string.app_brand), color = Palette.accent, style = MaterialTheme.typography.titleMedium)
                Title(stringResource(R.string.signIn_phoneTitle))
                Muted(stringResource(R.string.signIn_phoneHint))
                OutlinedTextField(
                    state.phone,
                    model::phone,
                    Modifier.fillMaxWidth(),
                    label = { Text(stringResource(R.string.signIn_phoneLabel)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                    singleLine = true,
                )
                Error(state.error)
                Button({ model.requestCall() }, Modifier.fillMaxWidth(), enabled = !state.busy && state.phone.isNotBlank()) {
                    Text(stringResource(R.string.signIn_byCall))
                }
                OutlinedButton({ model.requestCode() }, Modifier.fillMaxWidth(), enabled = !state.busy && state.phone.isNotBlank()) {
                    Text(stringResource(R.string.signIn_byTelegram))
                }
            }
            is Step.Code -> {
                Title(stringResource(R.string.signIn_codeTitle))
                Muted(stringResource(R.string.signIn_codeSent, step.verification.phone))
                OutlinedTextField(
                    state.code,
                    { model.code(it.take(6)) },
                    Modifier.fillMaxWidth(),
                    label = { Text(stringResource(R.string.signIn_codeLabel)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                    singleLine = true,
                )
                Error(state.error)
                Button(model::login, Modifier.fillMaxWidth(), enabled = !state.busy && state.code.isNotBlank()) {
                    Text(stringResource(R.string.signIn_login))
                }
                Retry(
                    step.verification.retryAt,
                    state.busy,
                    listOf(
                        stringResource(R.string.signIn_resend) to { model.requestCode(step.verification.phone) },
                        stringResource(R.string.signIn_byCall) to { model.requestCall(step.verification.phone) },
                    ),
                )
                TextButton(model::changePhone) { Text(stringResource(R.string.signIn_changePhone)) }
            }
            is Step.Call -> {
                val context = LocalContext.current
                val callPhone = step.verification.callPhone.orEmpty()
                Title(stringResource(R.string.signIn_callTitle))
                Muted(stringResource(R.string.signIn_callHint, formatPhone(phoneDigits(step.verification.phone))))
                TextButton({ context.startActivity(Intent(Intent.ACTION_DIAL, "tel:+$callPhone".toUri())) }) {
                    Text(formatPhone(callPhone), style = MaterialTheme.typography.headlineSmall)
                }
                if (state.waiting) {
                    Muted(stringResource(R.string.signIn_callWaiting))
                }
                Error(state.error)
                Retry(
                    step.verification.retryAt,
                    state.busy,
                    listOf(
                        stringResource(R.string.signIn_callAgain) to { model.requestCall(step.verification.phone) },
                        stringResource(R.string.signIn_byTelegram) to { model.requestCode(step.verification.phone) },
                    ),
                )
                TextButton(model::changePhone) { Text(stringResource(R.string.signIn_changePhone)) }
            }
            is Step.Terms -> {
                Title(stringResource(R.string.signIn_termsTitle))
                Muted(stringResource(R.string.signIn_termsText))
                TextButton({ model.policy(true) }) { Text(stringResource(R.string.signIn_termsPolicy)) }
                Error(state.error)
                Button(model::login, Modifier.fillMaxWidth(), enabled = !state.busy) {
                    Text(stringResource(R.string.signIn_termsAccept))
                }
            }
        }
    }
}

/** Ошибка шага [error], если есть. */
@Composable
private fun Error(error: SignInError?) {
    when (error) {
        null -> Unit
        is SignInError.Api -> ErrorText(errorText(error.error))
        is SignInError.RetryIn -> ErrorText(stringResource(R.string.signIn_retryIn, duration(error.seconds)))
        SignInError.CallExpired -> ErrorText(stringResource(R.string.signIn_callExpired))
    }
}

/** Отсчёт до [retryAt], затем кнопки [actions] — повтор этим же способом и переход к другому. */
@Composable
private fun Retry(
    retryAt: Long,
    busy: Boolean,
    actions: List<Pair<String, () -> Unit>>,
) {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val left = maxOf(0, (retryAt - now + 999) / 1000)
    LaunchedEffect(now) {
        if (left > 0) {
            delay(1000)
            now = System.currentTimeMillis()
        }
    }
    if (left > 0) {
        Muted(stringResource(R.string.signIn_retryIn, duration(left)))
        return
    }
    actions.forEach { (label, run) ->
        OutlinedButton(run, Modifier.fillMaxWidth(), enabled = !busy) { Text(label) }
    }
}
