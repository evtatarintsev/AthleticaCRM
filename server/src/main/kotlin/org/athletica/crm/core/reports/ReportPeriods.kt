package org.athletica.crm.core.reports

import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.LocalDate
import kotlinx.datetime.daysUntil
import kotlinx.datetime.minus
import kotlinx.datetime.plus
import org.athletica.crm.api.generated.models.ReportFilter
import org.athletica.crm.core.DateRange
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.errors.ensureNotNull

/**
 * Период отчёта: `from` ≤ `to`, не длиннее [MAX_DAYS] дней и не заходит в будущее.
 * Создаётся только через [of].
 */
class ReportPeriod private constructor(
    /** Даты периода включительно. */
    val range: DateRange,
) {
    companion object {
        /** Наибольшая длина периода в днях. */
        const val MAX_DAYS = 366

        /** Период [from] … [to] при сегодняшней дате [today]. */
        fun of(
            from: LocalDate?,
            to: LocalDate?,
            today: LocalDate,
        ): ReportPeriod {
            ensureNotNull(from) { invalid("Укажите начало периода") }
            ensureNotNull(to) { invalid("Укажите конец периода") }
            ensure(from <= to) { invalid("Начало периода позже его конца") }
            ensure(to <= today) { invalid("Период не может заходить в будущее") }
            ensure(from.daysUntil(to) < MAX_DAYS) { invalid("Период не может быть длиннее $MAX_DAYS дней") }
            return ReportPeriod(DateRange(from, to))
        }

        /** Ошибка периода с сообщением [message]. */
        private fun invalid(message: String) = CommonDomainError("REPORT_PERIOD_INVALID", message)
    }
}

/** Период отчёта [period] и прошлый период [basePeriod], с которым он сравнивается. */
data class ReportPeriods(
    /** Даты периода включительно. */
    val period: DateRange,
    /** Даты прошлого периода включительно. */
    val basePeriod: DateRange,
) {
    companion object {
        /**
         * Период из дат [filter] при сегодняшней дате [today] организации и прошлый период —
         * те же числа месяцем раньше.
         */
        fun of(
            filter: ReportFilter,
            today: LocalDate,
        ): ReportPeriods {
            val period = ReportPeriod.of(filter.from, filter.to, today).range
            return ReportPeriods(period, DateRange(period.from.monthBefore(), period.to.monthBefore()))
        }

        /**
         * То же число месяцем раньше. Последний день месяца переходит в последний день прошлого
         * месяца, число, которого в прошлом месяце нет, — тоже в его последний день.
         */
        private fun LocalDate.monthBefore(): LocalDate {
            val firstOfMonth = LocalDate(year, month, 1)
            return if (plus(1, DateTimeUnit.DAY).day == 1) {
                firstOfMonth.minus(1, DateTimeUnit.DAY)
            } else {
                minus(1, DateTimeUnit.MONTH)
            }
        }
    }
}
