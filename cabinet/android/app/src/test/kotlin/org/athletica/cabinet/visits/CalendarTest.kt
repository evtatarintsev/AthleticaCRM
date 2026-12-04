package org.athletica.cabinet.visits

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import org.athletica.cabinet.api.generated.AttendancePresence
import org.athletica.cabinet.api.generated.ClientAppVisitSchema
import org.athletica.cabinet.api.generated.ClientAppVisitsResponse
import org.athletica.cabinet.api.generated.SessionId
import kotlin.test.Test
import kotlin.test.assertEquals

/** Повторяет `visits/calendar.test.ts` веба. */
class CalendarTest {
    /** Посещение [day] ноября с отметкой [presence]. */
    private fun visit(
        day: Int,
        presence: AttendancePresence,
    ) = ClientAppVisitSchema(SessionId("s$day"), LocalDate(2026, 11, day), LocalTime(18, 0), "Футбол", presence)

    /** Ноябрь 2026 (начинается в воскресенье): был 3-го, не был 13-го, сегодня 20-е, впереди 20-е и 24-е. */
    private val november =
        ClientAppVisitsResponse(
            monthStart = LocalDate(2026, 11, 1),
            visits = listOf(visit(3, AttendancePresence.PRESENT), visit(13, AttendancePresence.ABSENT)),
            presentCount = 1,
            planned = listOf(LocalDate(2026, 11, 20), LocalDate(2026, 11, 24)),
            today = LocalDate(2026, 11, 20),
        )

    @Test
    fun `месяц с понедельника — пустые клетки до первого числа и все дни месяца`() {
        val cells = monthCells(november)

        assertEquals(List(6) { null }, cells.take(6))
        assertEquals(CalendarDay(1, DayState.NONE), cells[6])
        assertEquals(6 + 30, cells.size)
    }

    @Test
    fun `был, не был, сегодня важнее впереди, впереди`() {
        val states = monthCells(november).filterNotNull().associate { it.day to it.state }

        assertEquals(
            listOf(DayState.WAS, DayState.MISS, DayState.TODAY, DayState.PLAN, DayState.NONE),
            listOf(3, 13, 20, 24, 25).map { states[it] },
        )
    }
}
