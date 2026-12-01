package org.athletica.crm.domain.attendance

import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.entityids.AttendanceLabelId
import org.athletica.crm.core.errors.AppError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Тесты смарт-конструктора отметки: «не пришёл без метки» непредставимо. */
class AttendanceMarkTest {
    private val label = AttendanceLabelId.new()

    /** Код ошибки из [result]; успех роняет тест. */
    private inline fun code(block: () -> Unit): String = assertFailsWith<AppError> { block() }.code

    @Test
    fun `отсутствие без меток создать нельзя`() {
        assertEquals("ATTENDANCE_ABSENCE_REQUIRES_LABEL", code { AttendanceMark.Absent.from(emptySet()) })
    }

    @Test
    fun `отсутствие с меткой создаётся`() {
        val mark = AttendanceMark.Absent.from(setOf(label))

        assertEquals(AttendancePresence.ABSENT, mark.presence)
        assertEquals(setOf(label), mark.labelIds)
    }

    @Test
    fun `отметка из состояния не пришёл без меток отклоняется`() {
        assertEquals("ATTENDANCE_ABSENCE_REQUIRES_LABEL", code { AttendanceMark.from(AttendancePresence.ABSENT, emptyList()) })
    }

    @Test
    fun `присутствие без меток допустимо`() {
        assertEquals<AttendanceMark>(AttendanceMark.Present(), AttendanceMark.from(AttendancePresence.PRESENT, emptyList()))
    }

    @Test
    fun `метки у неотмеченного участника отклоняются`() {
        assertEquals("ATTENDANCE_LABELS_WITHOUT_PRESENCE", code { AttendanceMark.from(null, listOf(label)) })
    }

    @Test
    fun `без присутствия и меток — не отмечен`() {
        assertEquals<AttendanceMark>(AttendanceMark.Unmarked, AttendanceMark.from(null, emptyList()))
    }
}
