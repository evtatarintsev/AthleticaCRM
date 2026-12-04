package org.athletica.cabinet.visits

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.datetime.DatePeriod
import kotlinx.datetime.LocalDate
import kotlinx.datetime.plus
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.ClientAppVisitsResponse
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.ScreenHead
import org.athletica.cabinet.ui.formatDate
import org.athletica.cabinet.ui.rememberLoaded

/** Сводка «N из M» месяца [month]: N — отметки «был», M — все отметки месяца. */
@Composable
private fun summary(month: ClientAppVisitsResponse) = stringResource(R.string.visits_summary, month.presentCount, month.visits.size)

/** Карточка посещений текущего месяца профиля [profile] на главной: «N из M» и переход к календарю [onOpen]. */
@Composable
fun VisitsBlock(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val (state, reload) = rememberLoaded("visits/${profile.orgId.value}/${profile.clientId.value}/null") { api.visits(profile.orgId, profile.clientId) }
    LoadedContent(state, reload) {
        CabinetCard(modifier, onClick = onOpen) {
            Muted(stringResource(R.string.visits_monthTitle))
            Text(summary(it), style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.visits_open), color = Palette.accent)
        }
    }
}

/** Цвета клетки дня [state]: фон и текст. */
private fun colors(state: DayState): Pair<Color, Color> =
    when (state) {
        DayState.WAS -> Palette.accent to Color.White
        DayState.MISS -> Palette.dangerSoft to Palette.danger
        DayState.TODAY -> Color.Transparent to Palette.accent
        DayState.PLAN -> Palette.accentSoft to Palette.text
        DayState.NONE -> Color.Transparent to Palette.text
    }

/** Подпись состояния дня [state] для экранного диктора; у обычного дня её нет. */
@Composable
private fun dayLabel(state: DayState): String? =
    when (state) {
        DayState.WAS -> stringResource(R.string.visits_present)
        DayState.MISS -> stringResource(R.string.visits_absent)
        DayState.TODAY -> stringResource(R.string.visits_today)
        DayState.PLAN -> stringResource(R.string.visits_planned)
        DayState.NONE -> null
    }

/**
 * Календарь посещений профиля [profile]: месяц со стрелками, сводка «N из M» и дни — был, не был,
 * сегодня, занятие впереди. [onBack] — вернуться туда, откуда открыт.
 */
@Composable
fun VisitsScreen(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    onBack: () -> Unit,
) {
    val locale = LocalConfiguration.current.locales[0]
    var monthOf by remember { mutableStateOf<LocalDate?>(null) }
    val (state, reload) =
        rememberLoaded("visits/${profile.orgId.value}/${profile.clientId.value}/$monthOf") { api.visits(profile.orgId, profile.clientId, monthOf) }
    ScreenHead(stringResource(R.string.visits_title), onBack)
    LoadedContent(state, reload) { month ->
        CabinetCard {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                IconButton({ monthOf = (monthOf ?: month.monthStart).plus(DatePeriod(months = -1)) }) {
                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.visits_previous))
                }
                Text(formatDate(month.monthStart, "LLLL yyyy", locale).replaceFirstChar { it.titlecase(locale) })
                IconButton({ monthOf = (monthOf ?: month.monthStart).plus(DatePeriod(months = 1)) }) {
                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, stringResource(R.string.visits_following))
                }
            }
            if (month.visits.isEmpty()) {
                Muted(stringResource(R.string.visits_empty))
            } else {
                Text(summary(month), style = MaterialTheme.typography.titleLarge)
            }
            val monday = LocalDate(2024, 2, 5)
            val weekdays = List(7) { formatDate(monday.plus(DatePeriod(days = it)), "EEE", locale) }
            (weekdays.map { null to it } + monthCells(month).map { it to (it?.day?.toString() ?: "") }).chunked(7).forEach { week ->
                Row(Modifier.fillMaxWidth()) {
                    week.forEach { (cell, text) ->
                        val (background, color) = cell?.let { colors(it.state) } ?: (Color.Transparent to Palette.muted)
                        val label = cell?.let { dayLabel(it.state) }
                        Box(
                            Modifier
                                .weight(1f)
                                .aspectRatio(1f)
                                .padding(3.dp)
                                .background(background, CircleShape)
                                .semantics { label?.let { contentDescription = "$text, $it" } },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(text, color = color, style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    repeat(7 - week.size) { Box(Modifier.weight(1f)) }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                listOf(DayState.WAS, DayState.MISS, DayState.PLAN).forEach {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Box(Modifier.size(10.dp).background(colors(it).first, CircleShape))
                        Muted(dayLabel(it).orEmpty())
                    }
                }
            }
        }
    }
}
