package org.athletica.cabinet.chat

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.cabinet.Avatar
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette

/** Пузырь сообщения [text]; [mine] — своё, справа и морского цвета; [author] — подпись над текстом. */
@Composable
private fun Bubble(
    text: String,
    mine: Boolean = false,
    author: String? = null,
) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = if (mine) Arrangement.End else Arrangement.Start) {
        Surface(
            Modifier.widthIn(max = 280.dp),
            shape = RoundedCornerShape(20.dp),
            color = if (mine) Palette.accent else Palette.surface,
            contentColor = if (mine) Color.White else Palette.text,
        ) {
            Column(Modifier.padding(14.dp)) {
                author?.let { Text(it, fontWeight = FontWeight.Bold) }
                Text(text)
            }
        }
    }
}

/**
 * Заглушка раздела «Чат» до API переписки: шапка с организацией профиля [profile], статичный пример
 * переписки и выключенное поле ввода с подписью. Запросов к серверу нет.
 */
@Composable
fun ChatScreen(profile: ClientAppProfileSchema) {
    CabinetCard {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Avatar(profile.orgName.take(1))
            Column {
                Text(profile.orgName, style = MaterialTheme.typography.titleMedium)
                Muted(stringResource(R.string.chat_replies))
            }
        }
    }
    Muted(stringResource(R.string.chat_yesterday), Modifier.fillMaxWidth())
    Bubble(stringResource(R.string.chat_message1), author = stringResource(R.string.chat_admin))
    Bubble(stringResource(R.string.chat_message2), mine = true)
    Bubble(stringResource(R.string.chat_message3))
    Row(verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(
            "",
            {},
            Modifier.weight(1f),
            enabled = false,
            placeholder = { Text(stringResource(R.string.chat_placeholder)) },
        )
        IconButton({}, enabled = false) { Icon(Icons.AutoMirrored.Filled.Send, stringResource(R.string.chat_send)) }
    }
    Muted(stringResource(R.string.chat_soon))
}
