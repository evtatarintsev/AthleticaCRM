package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.ScheduleWidgetsApi
import org.athletica.crm.api.generated.models.CreateScheduleWidgetRequest
import org.athletica.crm.api.generated.models.EditScheduleWidgetRequest
import org.athletica.crm.api.generated.models.ScheduleWidgetDetailResponse
import org.athletica.crm.api.generated.models.ScheduleWidgetIdRequest
import org.athletica.crm.api.generated.models.ScheduleWidgetListResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ScheduleWidgetId
import org.athletica.crm.domain.widgets.ScheduleWidgets
import org.athletica.crm.domain.widgets.WidgetSettings
import org.athletica.crm.read.ReadViews
import org.athletica.crm.storage.Database

/** Реализация [ScheduleWidgetsApi]: виджеты расписания текущего филиала. */
context(db: Database)
fun scheduleWidgetsApi(widgets: ScheduleWidgets, views: ReadViews): ScheduleWidgetsApi =
    object : ScheduleWidgetsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): ScheduleWidgetListResponse = db.transaction { views.widgetList.list() }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, id: ScheduleWidgetId): ScheduleWidgetDetailResponse = db.transaction { views.widgetList.byId(id) }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateScheduleWidgetRequest): ScheduleWidgetDetailResponse =
            db.transaction {
                widgets.new(body.id, body.name, body.settings()).save()
                views.widgetList.byId(body.id)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun edit(call: RoutingCall, body: EditScheduleWidgetRequest): ScheduleWidgetDetailResponse =
            db.transaction {
                widgets.byId(body.id).withNew(body.name, body.settings()).save()
                views.widgetList.byId(body.id)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun regenerateKey(call: RoutingCall, body: ScheduleWidgetIdRequest): ScheduleWidgetDetailResponse =
            db.transaction {
                widgets.byId(body.id).regenerateKey()
                views.widgetList.byId(body.id)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: ScheduleWidgetIdRequest) {
            db.transaction { widgets.byId(body.id).delete() }
        }
    }

/** Настройки нового виджета из запроса создания. */
private fun CreateScheduleWidgetRequest.settings() = WidgetSettings(enabled, horizon, showCoaches, showHall, showDisciplines, excludedGroupIds)

/** Настройки виджета из запроса редактирования. */
private fun EditScheduleWidgetRequest.settings() = WidgetSettings(enabled, horizon, showCoaches, showHall, showDisciplines, excludedGroupIds)
