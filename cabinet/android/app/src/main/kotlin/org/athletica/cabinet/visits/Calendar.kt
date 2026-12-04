package org.athletica.cabinet.visits

import kotlinx.datetime.DatePeriod
import kotlinx.datetime.LocalDate
import kotlinx.datetime.daysUntil
import kotlinx.datetime.plus
import org.athletica.cabinet.api.generated.AttendancePresence
import org.athletica.cabinet.api.generated.ClientAppVisitsResponse

/** День календаря посещений: был, не был, сегодня, занятие впереди или обычный день. */
enum class DayState { WAS, MISS, TODAY, PLAN, NONE }

/** Число месяца [day] с состоянием [state]. */
data class CalendarDay(
    /** Число месяца. */
    val day: Int,
    /** Состояние дня. */
    val state: DayState,
)

/**
 * Клетки календаря месяца [month] с понедельника: `null` — пустые клетки перед первым числом,
 * дальше дни с состоянием. «Был» важнее «не был», отметка — важнее «сегодня», «сегодня» — важнее
 * «впереди». Порт `visits/calendar.ts` веба.
 */
fun monthCells(month: ClientAppVisitsResponse): List<CalendarDay?> {
    val first = LocalDate(month.monthStart.year, month.monthStart.month, 1)
    val length = first.daysUntil(first.plus(DatePeriod(months = 1)))
    val offset = first.dayOfWeek.ordinal
    val marked = { date: LocalDate, presence: AttendancePresence ->
        month.visits.any { it.date == date && it.presence == presence }
    }
    val state = { date: LocalDate ->
        when {
            marked(date, AttendancePresence.PRESENT) -> DayState.WAS
            marked(date, AttendancePresence.ABSENT) -> DayState.MISS
            date == month.today -> DayState.TODAY
            date in month.planned -> DayState.PLAN
            else -> DayState.NONE
        }
    }
    return List(offset) { null } + List(length) { CalendarDay(it + 1, state(first.plus(DatePeriod(days = it)))) }
}
