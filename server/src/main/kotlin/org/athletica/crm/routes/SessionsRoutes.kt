package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.SessionsApi
import org.athletica.crm.api.generated.models.CreateSessionRequest
import org.athletica.crm.api.generated.models.RescheduleSessionRequest
import org.athletica.crm.api.generated.models.SessionDetailResponse
import org.athletica.crm.api.generated.models.SetSessionEmployeesRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.sessions.Sessions
import org.athletica.crm.domain.sessions.cancel
import org.athletica.crm.domain.sessions.setEmployees
import org.athletica.crm.read.ReadViews
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.sessions.createSession
import org.athletica.crm.usecases.sessions.rescheduleSession

/** Реализация [SessionsApi]: занятия — карточка, создание, отмена, перенос и состав тренеров. */
context(db: Database)
fun sessionsApi(
    sessions: Sessions,
    employees: Employees,
    views: ReadViews,
): SessionsApi =
    object : SessionsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, id: SessionId): SessionDetailResponse = db.transaction { views.sessionDetail.detail(id) }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateSessionRequest): SessionDetailResponse =
            db.transaction {
                createSession(
                    sessions = sessions,
                    employees = employees,
                    id = body.id,
                    groupId = body.groupId,
                    date = body.date,
                    startTime = body.startTime,
                    endTime = body.endTime,
                    hallId = body.hallId,
                    employeeIds = body.employeeIds,
                    notes = body.notes,
                )
                views.sessionDetail.detail(body.id)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun cancel(call: RoutingCall, id: SessionId) {
            db.transaction { sessions.byId(id).cancel() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun reschedule(call: RoutingCall, id: SessionId, body: RescheduleSessionRequest): SessionDetailResponse =
            db.transaction {
                rescheduleSession(sessions, id, body.newDate, body.newStartTime, body.newEndTime, body.newHallId)
                views.sessionDetail.detail(id)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun setEmployees(call: RoutingCall, body: SetSessionEmployeesRequest): SessionDetailResponse =
            db.transaction {
                val session = sessions.byId(body.sessionId)
                session.setEmployees(employees.byIds(body.employeeIds))
                views.sessionDetail.detail(body.sessionId)
            }
    }
