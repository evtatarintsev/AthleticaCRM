package org.athletica.crm.read.home

import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.TodaySessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.storage.Transaction

/**
 * Read-проекция расписания на день для главной страницы: запланированные занятия
 * с названиями группы и зала, отсортированные по времени начала.
 */
interface TodayScheduleView {
    /** Возвращает запланированные занятия за [date]. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun sessionsOn(date: LocalDate): TodaySessionsResponse
}
