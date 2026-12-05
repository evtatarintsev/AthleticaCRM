package org.athletica.crm.core.reports

import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.api.generated.models.ReportFilter
import org.athletica.crm.core.DateRange
import org.athletica.crm.core.errors.DomainError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Период отчёта и прошлый период «те же числа месяцем раньше» (изменение `reports-period`). */
class ReportPeriodsTest {
    private val today = LocalDate(2026, 11, 27)

    private fun d(
        year: Int,
        month: Int,
        day: Int,
    ) = LocalDate(year, month, day)

    /** Прошлый период для периода [from] … [to]. */
    private fun base(
        from: LocalDate,
        to: LocalDate,
    ): DateRange = ReportPeriods.of(ReportFilter(from, to), today).basePeriod

    @Test
    fun `период — выбранные даты`() {
        assertEquals(DateRange(d(2026, 10, 11), d(2026, 10, 20)), ReportPeriods.of(ReportFilter(d(2026, 10, 11), d(2026, 10, 20)), today).period)
        assertEquals(DateRange(d(2026, 11, 5), d(2026, 11, 5)), ReportPeriods.of(ReportFilter(d(2026, 11, 5), d(2026, 11, 5)), today).period)
    }

    @Test
    fun `те же числа месяцем раньше`() {
        assertEquals(DateRange(d(2026, 9, 11), d(2026, 9, 20)), base(d(2026, 10, 11), d(2026, 10, 20)))
    }

    @Test
    fun `весь месяц сравнивается со всем прошлым`() {
        assertEquals(DateRange(d(2026, 8, 1), d(2026, 8, 31)), base(d(2026, 9, 1), d(2026, 9, 30)))
        assertEquals(DateRange(d(2026, 2, 1), d(2026, 2, 28)), base(d(2026, 3, 1), d(2026, 3, 31)))
        assertEquals(DateRange(d(2024, 2, 1), d(2024, 2, 29)), base(d(2024, 3, 1), d(2024, 3, 31)))
    }

    @Test
    fun `числа нет в прошлом месяце — его последний день`() {
        assertEquals(DateRange(d(2026, 2, 1), d(2026, 2, 28)), base(d(2026, 3, 1), d(2026, 3, 30)))
        assertEquals(DateRange(d(2024, 2, 1), d(2024, 2, 29)), base(d(2024, 3, 1), d(2024, 3, 30)))
    }

    @Test
    fun `последний день месяца — последний день прошлого`() {
        assertEquals(DateRange(d(2026, 8, 31), d(2026, 8, 31)), base(d(2026, 9, 30), d(2026, 9, 30)))
    }

    @Test
    fun `граница года`() {
        assertEquals(DateRange(d(2025, 12, 1), d(2025, 12, 10)), base(d(2026, 1, 1), d(2026, 1, 10)))
    }

    @Test
    fun `период длиннее месяца пересекается с прошлым`() {
        assertEquals(DateRange(d(2025, 12, 1), d(2026, 5, 31)), base(d(2026, 1, 1), d(2026, 6, 30)))
    }

    @Test
    fun `неверный период отклоняется`() {
        listOf(
            ReportFilter(null, today),
            ReportFilter(today, null),
            ReportFilter(d(2026, 11, 20), d(2026, 11, 10)),
            ReportFilter(d(2026, 11, 20), d(2026, 11, 28)),
            ReportFilter(d(2025, 11, 26), today),
        ).forEach {
            assertEquals("REPORT_PERIOD_INVALID", assertFailsWith<DomainError> { ReportPeriods.of(it, today) }.code, it.toString())
        }
        assertEquals(DateRange(d(2025, 11, 27), today), ReportPeriods.of(ReportFilter(d(2025, 11, 27), today), today).period)
    }

    @Test
    fun `фильтр читается из JSON`() {
        assertEquals(ReportFilter(d(2026, 11, 1), d(2026, 11, 5)), Json.decodeFromString<ReportFilter>("""{"from":"2026-11-01","to":"2026-11-05"}"""))
        assertEquals(ReportFilter(), Json.decodeFromString<ReportFilter>("{}"))
    }
}
