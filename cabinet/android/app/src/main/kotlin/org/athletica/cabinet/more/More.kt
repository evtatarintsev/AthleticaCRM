package org.athletica.cabinet.more

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ExitToApp
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Phone
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.ui.errorText

/** Строка «Ещё» со значком [icon] и текстом [label]; [onClick] — `null` у неактивной строки с пометкой [note]; [danger] — красная. */
@Composable
private fun MoreRow(
    icon: ImageVector,
    label: String,
    onClick: (() -> Unit)?,
    note: String? = null,
    danger: Boolean = false,
) {
    val color = if (danger) Palette.danger else Palette.text
    Row(
        Modifier.fillMaxWidth().then(if (onClick == null) Modifier else Modifier.clickable(onClick = onClick)).padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(icon, null, tint = if (danger) Palette.danger else Palette.accent)
        Text(label, Modifier.weight(1f), color = if (onClick == null) Palette.muted else color)
        when {
            note != null -> Muted(note)
            !danger -> Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, tint = Palette.muted)
        }
    }
}

/**
 * Раздел «Ещё»: посещения [onVisits], пока не работающие «Дети и организации» и «Уведомления»,
 * «Устройства и вход» [onDevices], политика [onPolicy] и выход; [onSignedOut] — удалить сеанс с устройства.
 */
@Composable
fun MoreScreen(
    api: CabinetApi,
    onVisits: () -> Unit,
    onDevices: () -> Unit,
    onPolicy: () -> Unit,
    onSignedOut: suspend () -> Unit,
) {
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<ApiError?>(null) }
    val scope = rememberCoroutineScope()
    val soon = stringResource(R.string.more_soon)
    Title(stringResource(R.string.more_title))
    CabinetCard { MoreRow(Icons.Filled.DateRange, stringResource(R.string.more_visits), onVisits) }
    CabinetCard {
        MoreRow(Icons.Filled.Person, stringResource(R.string.more_profiles), null, soon)
        MoreRow(Icons.Filled.Notifications, stringResource(R.string.more_notifications), null, soon)
        MoreRow(Icons.Filled.Phone, stringResource(R.string.more_devices), onDevices)
    }
    CabinetCard {
        MoreRow(Icons.Filled.Lock, stringResource(R.string.more_policy), onPolicy)
        MoreRow(
            Icons.AutoMirrored.Filled.ExitToApp,
            stringResource(R.string.more_logout),
            onClick = {
                if (!busy) {
                    scope.launch {
                        busy = true
                        error = null
                        when (val result = api.logout()) {
                            is ApiResult.Success -> onSignedOut()
                            is ApiResult.Failure -> error = result.error
                        }
                        busy = false
                    }
                }
            },
            danger = true,
        )
    }
    error?.let { ErrorText(errorText(it)) }
}
