package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.NotificationsApi
import org.athletica.crm.api.generated.models.MarkNotificationsReadRequest
import org.athletica.crm.api.generated.models.NotificationItem
import org.athletica.crm.api.generated.models.NotificationSubjectSchema
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaClient
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaGroup
import org.athletica.crm.api.generated.models.NotificationSubjectSchemaNone
import org.athletica.crm.api.generated.models.NotificationsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.toNotificationId
import org.athletica.crm.domain.notifications.Notification
import org.athletica.crm.domain.notifications.NotificationSubject
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.storage.Database

/** Реализация [NotificationsApi]: уведомления текущего сотрудника и отметка о прочтении. */
context(db: Database)
fun notificationsApi(notifications: Notifications): NotificationsApi =
    object : NotificationsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, isRead: Boolean?): NotificationsResponse =
            db.transaction {
                NotificationsResponse(
                    notifications = notifications.of(isRead).map { it.toItem() },
                    unreadCount = notifications.unreadCount(),
                )
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun markAsRead(call: RoutingCall, body: MarkNotificationsReadRequest) {
            db.transaction { notifications.markAsRead(body.ids.map { it.toNotificationId() }) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun markAllRead(call: RoutingCall) {
            db.transaction { notifications.markAllAsRead() }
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
