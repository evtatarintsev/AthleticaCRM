package org.athletica.crm.domain.notifications

import kotlinx.serialization.json.Json
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.NotificationId
import org.athletica.crm.core.entityids.toNotificationId
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import kotlin.time.Clock

/** Реализация [Notifications] поверх таблиц `notifications` и `notification_recipients`; время новых уведомлений — по [clock]. */
class DbNotifications(private val clock: Clock) : Notifications {
    override fun new(content: NotificationContent, recipients: List<EmployeeId>): Notification = DbNotification(NotificationId.new(), content, recipients = recipients, createdAt = clock.now())

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun of(isRead: Boolean?): List<Notification> {
        val isReadFilter = if (isRead != null) "AND nr.is_read = :isRead" else ""

        return tr
            .sql(
                """
                SELECT n.id, n.content, nr.is_read, n.created_at
                FROM notifications n
                JOIN notification_recipients nr ON nr.notification_id = n.id
                WHERE nr.employee_id = :employeeId AND n.org_id = :orgId $isReadFilter
                ORDER BY n.created_at DESC
                LIMIT 50
                """.trimIndent(),
            )
            .bind("employeeId", ctx.employee.id)
            .bind("orgId", ctx.orgId)
            .bind("isRead", isRead)
            .list { row ->
                DbNotification(
                    id = row.asUuid("id").toNotificationId(),
                    content = Json.decodeFromString<NotificationContent>(row.asString("content")),
                    isRead = row.asBoolean("is_read"),
                    createdAt = row.asInstant("created_at"),
                )
            }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun unreadCount(): Int =
        tr
            .sql(
                """
                SELECT COUNT(*) AS cnt
                FROM notification_recipients nr
                JOIN notifications n ON n.id = nr.notification_id
                WHERE nr.employee_id = :employeeId AND n.org_id = :orgId AND nr.is_read = false
                """.trimIndent(),
            )
            .bind("employeeId", ctx.employee.id)
            .bind("orgId", ctx.orgId)
            .firstOrNull { row -> row.asLong("cnt") }
            ?.toInt() ?: 0

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun markAsRead(ids: List<NotificationId>) {
        if (ids.isEmpty()) {
            return
        }

        tr
            .sql(
                """
                UPDATE notification_recipients nr
                SET is_read = true, read_at = :now
                WHERE nr.notification_id = ANY(:ids)
                  AND nr.employee_id = :employeeId
                  AND EXISTS (
                      SELECT 1 FROM notifications n
                      WHERE n.id = nr.notification_id AND n.org_id = :orgId
                  )
                """.trimIndent(),
            )
            .bind("ids", ids)
            .bind("employeeId", ctx.employee.id)
            .bind("orgId", ctx.orgId)
            .bind("now", clock.now())
            .execute()
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun markAllAsRead() {
        tr
            .sql(
                """
                UPDATE notification_recipients nr
                SET is_read = true, read_at = :now
                WHERE nr.employee_id = :employeeId
                  AND nr.is_read = false
                  AND EXISTS (
                      SELECT 1 FROM notifications n
                      WHERE n.id = nr.notification_id AND n.org_id = :orgId
                  )
                """.trimIndent(),
            )
            .bind("employeeId", ctx.employee.id)
            .bind("orgId", ctx.orgId)
            .bind("now", clock.now())
            .execute()
    }
}
