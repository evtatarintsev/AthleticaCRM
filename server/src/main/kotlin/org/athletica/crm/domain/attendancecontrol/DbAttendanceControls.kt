package org.athletica.crm.domain.attendancecontrol

import org.athletica.crm.core.RequestContext
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.stored

/** Репозиторий настроек контроля посещаемости поверх PostgreSQL. */
class DbAttendanceControls : AttendanceControls {
    context(ctx: RequestContext, tr: Transaction)
    override suspend fun current(): AttendanceControl =
        tr
            .sql(
                """
                SELECT overdue_task_enabled, overdue_task_delay_minutes
                FROM attendance_control_settings
                WHERE org_id = :orgId
                """.trimIndent(),
            )
            .bind("orgId", ctx.orgId)
            .firstOrNull { row ->
                val minutes = row.asInt("overdue_task_delay_minutes")
                DbAttendanceControl(
                    overdueTaskEnabled = row.asBoolean("overdue_task_enabled"),
                    overdueTaskDelay = stored("окно закрытия журнала $minutes") { JournalCloseDelay.from(minutes) },
                )
            }
            ?: DbAttendanceControl(AttendanceControl.DEFAULT_OVERDUE_TASK_ENABLED, JournalCloseDelay.DEFAULT)
}
