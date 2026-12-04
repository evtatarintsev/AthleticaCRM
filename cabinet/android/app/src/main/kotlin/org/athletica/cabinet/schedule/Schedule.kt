package org.athletica.cabinet.schedule

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlinx.datetime.DatePeriod
import kotlinx.datetime.LocalDate
import kotlinx.datetime.minus
import kotlinx.datetime.plus
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppAbsenceNoticeRequest
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.ClientAppScheduleSessionSchema
import org.athletica.cabinet.api.generated.SessionStatus
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.Tag
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.ui.dayMonth
import org.athletica.cabinet.ui.errorText
import org.athletica.cabinet.ui.formatDate
import org.athletica.cabinet.ui.hhmm
import org.athletica.cabinet.ui.rememberLoaded
import java.util.Locale

/** Заголовок дня [date]: «Сегодня, 20 ноября» для [today], иначе «Вторник, 17 ноября». */
@Composable
private fun dayTitle(
    date: LocalDate,
    today: LocalDate,
    locale: Locale,
): String {
    if (date == today) {
        return stringResource(R.string.schedule_today, dayMonth(date, locale))
    }
    return "${formatDate(date, "EEEE", locale).replaceFirstChar { it.titlecase(locale) }}, ${dayMonth(date, locale)}"
}

/** Зал и тренеры занятия [session] одной строкой. */
private fun place(session: ClientAppScheduleSessionSchema) = (listOf(session.hallName) + session.coaches).joinToString(" · ")

/**
 * Карточка ближайшего занятия профиля [profile] на главной: день и время, группа, зал и тренер, метка
 * «Вы предупредили клуб». Вся карточка открывает расписание [onOpen] на неделе занятия; без занятия —
 * на текущей неделе.
 */
@Composable
fun NextSessionBlock(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    onOpen: (LocalDate?) -> Unit,
) {
    val locale = LocalConfiguration.current.locales[0]
    val (state, reload) = rememberLoaded("next/${profile.orgId.value}/${profile.clientId.value}") { api.schedule(profile.orgId, profile.clientId) }
    LoadedContent(state, reload) { week ->
        val next = week.next
        if (next == null) {
            CabinetCard(onClick = { onOpen(null) }) {
                Text(stringResource(R.string.schedule_next), style = MaterialTheme.typography.titleMedium)
                Muted(stringResource(R.string.schedule_noNext))
            }
            return@LoadedContent
        }
        Card(
            { onOpen(next.date) },
            Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = Palette.accent, contentColor = Color.White),
        ) {
            Column(Modifier.fillMaxWidth().padding(20.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(stringResource(R.string.schedule_next), style = MaterialTheme.typography.labelMedium)
                Text("${dayTitle(next.date, week.today, locale)}, ${hhmm(next.startTime)}", style = MaterialTheme.typography.titleLarge)
                Text(listOfNotNull(next.groupName, place(next)).joinToString(" · "))
                if (next.absenceNoticeAt != null) {
                    Tag(stringResource(R.string.schedule_notified))
                }
            }
        }
    }
}

/** Метки занятия [session]: отмена, перенос с прежним временем, проведение, предупреждение. */
@Composable
private fun Marks(
    session: ClientAppScheduleSessionSchema,
    today: LocalDate,
    locale: Locale,
) {
    if (session.status == SessionStatus.CANCELLED) {
        Tag(stringResource(R.string.schedule_cancelled), Palette.dangerSoft, Palette.danger)
    }
    session.movedFrom?.let { moved ->
        val from = if (moved.date == session.date) hhmm(moved.startTime) else "${dayTitle(moved.date, today, locale)}, ${hhmm(moved.startTime)}"
        Tag(stringResource(R.string.schedule_movedFrom, from), Palette.warningSoft, Palette.warningText)
    }
    if (session.status == SessionStatus.COMPLETED) {
        Tag(stringResource(R.string.schedule_completed))
    }
    if (session.absenceNoticeAt != null) {
        Tag(stringResource(R.string.schedule_notified))
    }
}

/**
 * Раздел «Расписание» профиля [profile]: неделя со стрелками и все занятия недели списком с
 * заголовками дней; «Не придём» / отмена предупреждения у запланированных и ещё не начавшихся.
 * [initialDate] — день недели, которую открыть первой (`null` — текущая неделя).
 */
@Composable
fun ScheduleScreen(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    initialDate: LocalDate?,
) {
    val locale = LocalConfiguration.current.locales[0]
    var weekOf by remember { mutableStateOf(initialDate) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<ApiError?>(null) }
    val scope = rememberCoroutineScope()
    val (state, reload) =
        rememberLoaded("schedule/${profile.orgId.value}/${profile.clientId.value}/$weekOf") {
            api.schedule(profile.orgId, profile.clientId, weekOf)
        }
    val notice = { create: Boolean, session: ClientAppScheduleSessionSchema ->
        scope.launch {
            busy = true
            error = null
            val request = ClientAppAbsenceNoticeRequest(profile.orgId, profile.clientId, session.sessionId)
            when (val result = if (create) api.absenceNoticesCreate(request) else api.absenceNoticesCancel(request)) {
                is ApiResult.Success -> reload()
                is ApiResult.Failure -> error = result.error
            }
            busy = false
        }
        Unit
    }
    Title(stringResource(R.string.schedule_title))
    LoadedContent(state, reload) { week ->
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            IconButton({ weekOf = (weekOf ?: week.weekStart).minus(DatePeriod(days = 7)) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.schedule_previous))
            }
            Text("${dayMonth(week.weekStart, locale)} – ${dayMonth(week.weekStart.plus(DatePeriod(days = 6)), locale)}")
            IconButton({ weekOf = (weekOf ?: week.weekStart).plus(DatePeriod(days = 7)) }) {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, stringResource(R.string.schedule_following))
            }
        }
        val days = week.sessions.groupBy { it.date }
        if (days.isEmpty()) {
            Muted(stringResource(R.string.schedule_empty))
        }
        days.forEach { (date, sessions) ->
            Text(dayTitle(date, week.today, locale), style = MaterialTheme.typography.titleMedium)
            sessions.forEach { session ->
                val open = session.status == SessionStatus.SCHEDULED && !session.hasStarted
                val faded = session.status != SessionStatus.SCHEDULED
                CabinetCard(Modifier.alpha(if (faded) 0.6f else 1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Column {
                            Text(hhmm(session.startTime), fontWeight = FontWeight.Bold)
                            Muted(hhmm(session.endTime))
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            session.groupName?.let { Text(it, fontWeight = FontWeight.Bold) }
                            Muted(place(session))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Marks(session, week.today, locale)
                            }
                            if (open && session.absenceNoticeAt == null) {
                                OutlinedButton({ notice(true, session) }, enabled = !busy) { Text(stringResource(R.string.schedule_notify)) }
                            } else if (open) {
                                TextButton({ notice(false, session) }, enabled = !busy) { Text(stringResource(R.string.schedule_cancelNotice)) }
                            }
                        }
                    }
                }
            }
        }
        error?.let { ErrorText(errorText(it)) }
    }
}
