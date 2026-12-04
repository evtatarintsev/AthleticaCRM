package org.athletica.cabinet.devices

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AccountBox
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Phone
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppSessionSchema
import org.athletica.cabinet.api.generated.ClientAppTerminateSessionRequest
import org.athletica.cabinet.api.generated.DevicePlatform
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.ScreenHead
import org.athletica.cabinet.ui.ago
import org.athletica.cabinet.ui.errorText
import org.athletica.cabinet.ui.rememberLoaded
import kotlin.time.Clock

/** Браузер и система сеанса [session]: «Safari · iOS»; `null` — не распознаны. */
private fun deviceName(session: ClientAppSessionSchema): String? = listOfNotNull(session.browser, session.os).joinToString(" · ").ifEmpty { null }

/** Строка сеанса [session] с подписью [detail] и необязательной кнопкой [action] справа. */
@Composable
private fun Device(
    session: ClientAppSessionSchema,
    detail: String,
    action: (@Composable () -> Unit)? = null,
) {
    val mobile = session.platform == DevicePlatform.IOS || session.platform == DevicePlatform.ANDROID
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Icon(if (mobile) Icons.Filled.Phone else Icons.Filled.AccountBox, null, tint = Palette.accent)
        Column(Modifier.weight(1f)) {
            Text(deviceName(session) ?: stringResource(R.string.devices_unknown))
            if (detail.isNotEmpty()) {
                Muted(detail)
            }
        }
        action?.invoke()
    }
}

/** Подтверждение: вопрос [question], кнопка [confirm] выполняет [onConfirm], «Отмена» — [onCancel]. */
@Composable
private fun Confirm(
    question: String,
    confirm: String,
    busy: Boolean,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    Text(question)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(onConfirm, enabled = !busy, colors = ButtonDefaults.buttonColors(containerColor = Palette.danger)) { Text(confirm) }
        OutlinedButton(onCancel, enabled = !busy) { Text(stringResource(R.string.devices_cancel)) }
    }
}

/**
 * «Устройства и вход»: это устройство, завершение всех других сеансов с подтверждением, активные
 * сеансы с крестиком без подтверждения, номер входа и удаление аккаунта. [onBack] — вернуться в «Ещё»;
 * [onSignedOut] — аккаунт удалён, сеанс удаляется с устройства.
 */
@Composable
fun DevicesScreen(
    api: CabinetApi,
    onBack: () -> Unit,
    onSignedOut: suspend () -> Unit,
) {
    val locale = LocalConfiguration.current.locales[0]
    var error by remember { mutableStateOf<ApiError?>(null) }
    var busy by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val (state, reload) = rememberLoaded("sessions") { api.sessions() }
    val run = { action: suspend () -> ApiResult<Unit>, onDone: suspend () -> Unit ->
        scope.launch {
            busy = true
            error = null
            val result = action()
            busy = false
            confirm = null
            when (result) {
                is ApiResult.Success -> onDone()
                is ApiResult.Failure -> error = result.error
            }
        }
        Unit
    }
    ScreenHead(stringResource(R.string.devices_title), onBack)
    LoadedContent(state, reload) { response ->
        val now = Clock.System.now()
        val (current, others) = response.sessions.partition { it.current }
        CabinetCard {
            Muted(stringResource(R.string.devices_current))
            current.forEach { Device(it, it.ip.orEmpty()) }
            when {
                others.isEmpty() -> Muted(stringResource(R.string.devices_noOthers))
                confirm == OTHERS ->
                    Confirm(
                        stringResource(R.string.devices_terminateOthersQuestion),
                        stringResource(R.string.devices_terminateOthersConfirm),
                        busy,
                        onConfirm = { run(api::sessionsTerminateOthers) { reload() } },
                        onCancel = { confirm = null },
                    )
                else -> {
                    OutlinedButton({ confirm = OTHERS }, enabled = !busy) {
                        Text(stringResource(R.string.devices_terminateOthers), color = Palette.danger)
                    }
                    Muted(stringResource(R.string.devices_terminateOthersHint))
                }
            }
        }
        if (others.isNotEmpty()) {
            CabinetCard {
                Muted(stringResource(R.string.devices_active))
                others.forEach {
                    val name = deviceName(it) ?: stringResource(R.string.devices_unknown)
                    Device(it, listOfNotNull(it.ip, ago(it.lastSeenAt, now, locale)).joinToString(" · ")) {
                        IconButton({ run({ api.sessionsTerminate(ClientAppTerminateSessionRequest(it.id)) }) { reload() } }, enabled = !busy) {
                            Icon(Icons.Filled.Close, stringResource(R.string.devices_terminateNamed, name))
                        }
                    }
                }
            }
        }
        Muted(stringResource(R.string.devices_phone, response.phone))
        if (confirm == DELETE) {
            CabinetCard {
                Confirm(
                    stringResource(R.string.devices_deleteWarning),
                    stringResource(R.string.devices_deleteConfirm),
                    busy,
                    onConfirm = { run(api::accountDelete, onSignedOut) },
                    onCancel = { confirm = null },
                )
            }
        } else {
            TextButton({ confirm = DELETE }) { Text(stringResource(R.string.devices_delete), color = Palette.danger) }
        }
        error?.let { ErrorText(errorText(it)) }
    }
}

/** Подтверждение завершения других сеансов. */
private const val OTHERS = "others"

/** Подтверждение удаления аккаунта. */
private const val DELETE = "delete"
