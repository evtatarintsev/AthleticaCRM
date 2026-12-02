package org.athletica.crm.routes

import org.athletica.crm.api.generated.models.MarkNotificationsReadRequest
import org.athletica.crm.api.generated.models.NotificationItem
import org.athletica.crm.api.generated.models.NotificationSubjectSchema
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaClient
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaGroup
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaNone
import org.athletica.crm.api.generated.models.NotificationsRequest
import org.athletica.crm.api.generated.models.NotificationsResponse
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.toNotificationId
import org.athletica.crm.domain.notifications.Notification
import org.athletica.crm.domain.notifications.NotificationSubject
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.storage.Database

/**
 * Регистрирует маршруты модуля уведомлений.
 *
 * GET  /notifications              — список уведомлений текущего сотрудника.
 * POST /notifications/mark-as-read — отмечает переданные id прочитанными.
 * POST /notifications/mark-all-read — отмечает все уведомления сотрудника прочитанными.
 */
context(db: Database)
fun RouteWithContext.notificationsRoutes(notifications: Notifications) {
    route("/notifications") {
        get<NotificationsRequest, NotificationsResponse>("") { request ->
            db.transaction {
                NotificationsResponse(
                    notifications = notifications.of(request.isRead).map { it.toItem() },
                    unreadCount = notifications.unreadCount(),
                )
            }
        }

        post<MarkNotificationsReadRequest, Unit>("/mark-as-read") { request ->
            db.transaction {
                notifications.markAsRead(request.ids.map { it.toNotificationId() })
            }
        }

        post<Unit, Unit>("/mark-all-read") {
            db.transaction {
                notifications.markAllAsRead()
            }
        }
    }
}

/** Преобразует доменное [Notification] в схему ответа [NotificationItem] на языке читателя [ctx]. */
context(ctx: RequestContext)
private fun Notification.toItem() =
    NotificationItem(
        id = id.value,
        title = title(ctx.lang),
        body = body(ctx.lang),
        subject = subject.toSchema(),
        isRead = isRead,
        createdAt = createdAt,
    )

/** Преобразует объект уведомления в схему ответа. */
private fun NotificationSubject.toSchema(): NotificationSubjectSchema =
    when (this) {
        is NotificationSubject.None -> NotificationSubjectSchemaNone
        is NotificationSubject.Group -> NotificationSubjectSchemaGroup(id)
        is NotificationSubject.Client -> NotificationSubjectSchemaClient(id)
    }
