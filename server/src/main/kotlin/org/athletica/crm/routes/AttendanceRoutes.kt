package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import kotlinx.datetime.daysUntil
import org.athletica.crm.api.generated.AttendanceApi
import org.athletica.crm.api.generated.AttendanceLabelsApi
import org.athletica.crm.api.generated.models.AttendanceLabelListResponse
import org.athletica.crm.api.generated.models.AttendanceLabelRequest
import org.athletica.crm.api.generated.models.AttendanceLabelSchema
import org.athletica.crm.api.generated.models.ClientAttendanceResponse
import org.athletica.crm.api.generated.models.CompleteSessionRequest
import org.athletica.crm.api.generated.models.CreateAttendanceLabelRequest
import org.athletica.crm.api.generated.models.GroupAttendanceResponse
import org.athletica.crm.api.generated.models.JournalParticipantRequest
import org.athletica.crm.api.generated.models.MarkAttendanceRequest
import org.athletica.crm.api.generated.models.MarkRemainingAbsentRequest
import org.athletica.crm.api.generated.models.SessionDebitPreviewResponse
import org.athletica.crm.api.generated.models.SessionJournalResponse
import org.athletica.crm.api.generated.models.UpdateAttendanceLabelRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.domain.attendance.AttendanceLabel
import org.athletica.crm.domain.attendance.AttendanceLabels
import org.athletica.crm.domain.attendance.AttendanceMark
import org.athletica.crm.domain.attendance.SessionJournals
import org.athletica.crm.domain.sessions.Sessions
import org.athletica.crm.domain.sessions.complete
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.attendance.ClientAttendanceQuery
import org.athletica.crm.read.attendance.GroupAttendanceQuery
import org.athletica.crm.storage.Database
import kotlin.time.Clock

/** Предельная длина периода отчёта о посещаемости в днях, включая обе границы. */
internal const val MAX_ATTENDANCE_PERIOD_DAYS = 366

/** Реализация [AttendanceLabelsApi]: справочник меток посещаемости. */
context(db: Database)
fun attendanceLabelsApi(labels: AttendanceLabels): AttendanceLabelsApi =
    object : AttendanceLabelsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, includeArchived: Boolean): AttendanceLabelListResponse = db.transaction { AttendanceLabelListResponse(labels.list(includeArchived).map { it.toSchema() }) }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateAttendanceLabelRequest) {
            db.transaction { labels.new(body.id, body.name, body.scope).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateAttendanceLabelRequest) {
            db.transaction { labels.byId(body.id).renamed(body.name).movedTo(body.position).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun archive(call: RoutingCall, body: AttendanceLabelRequest) {
            db.transaction { labels.byId(body.id).archived().save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun restore(call: RoutingCall, body: AttendanceLabelRequest) {
            db.transaction { labels.byId(body.id).restored().save() }
        }
    }

/**
 * Реализация [AttendanceApi]: журнал занятия, проведение занятия и сводки посещаемости. Команды над
 * журналом отвечают обновлённым журналом, чтобы карточка занятия не делала повторный запрос.
 */
context(db: Database, clock: Clock)
fun attendanceApi(
    journals: SessionJournals,
    sessions: Sessions,
    views: ReadViews,
): AttendanceApi =
    object : AttendanceApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun journal(call: RoutingCall, sessionId: SessionId): SessionJournalResponse = db.transaction { views.sessionJournal.journal(sessionId, clock.now()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun debitPreview(call: RoutingCall, sessionId: SessionId): SessionDebitPreviewResponse = db.transaction { views.sessionDebitPreview.preview(sessionId, clock.now()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun journalMark(call: RoutingCall, body: MarkAttendanceRequest): SessionJournalResponse {
            val mark = AttendanceMark.from(body.presence, body.labelIds)
            return db.transaction {
                journals.byId(body.sessionId).mark(body.clientId, mark)
                views.sessionJournal.journal(body.sessionId, clock.now())
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun journalMarkRemainingAbsent(call: RoutingCall, body: MarkRemainingAbsentRequest): SessionJournalResponse =
            db.transaction {
                journals.byId(body.sessionId).markRemainingAbsent(body.labelId)
                views.sessionJournal.journal(body.sessionId, clock.now())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun journalAddParticipant(call: RoutingCall, body: JournalParticipantRequest): SessionJournalResponse =
            db.transaction {
                journals.byId(body.sessionId).addOneTime(body.clientId)
                views.sessionJournal.journal(body.sessionId, clock.now())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun journalRemoveParticipant(call: RoutingCall, body: JournalParticipantRequest): SessionJournalResponse =
            db.transaction {
                journals.byId(body.sessionId).removeOneTime(body.clientId)
                views.sessionJournal.journal(body.sessionId, clock.now())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun complete(call: RoutingCall, body: CompleteSessionRequest): SessionJournalResponse =
            db.transaction {
                sessions.byId(body.sessionId).complete()
                views.sessionJournal.journal(body.sessionId, clock.now())
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun group(
            call: RoutingCall,
            groupId: GroupId,
            from: LocalDate,
            to: LocalDate,
        ): GroupAttendanceResponse {
            ensureAttendancePeriod(from, to)
            return db.transaction { views.groupAttendance.summary(GroupAttendanceQuery(groupId, from, to)) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun client(
            call: RoutingCall,
            clientId: ClientId,
            from: LocalDate,
            to: LocalDate,
        ): ClientAttendanceResponse {
            ensureAttendancePeriod(from, to)
            return db.transaction { views.clientAttendance.list(ClientAttendanceQuery(clientId, from, to)) }
        }
    }

/** Схема метки для ответа. */
private fun AttendanceLabel.toSchema() = AttendanceLabelSchema(id = id, name = name, scope = scope, position = position, isArchived = isArchived)

/** Проверяет период отчёта [from]..[to]: конец не раньше начала и не длиннее [MAX_ATTENDANCE_PERIOD_DAYS]. */
context(ctx: RequestContext)
private fun ensureAttendancePeriod(from: LocalDate, to: LocalDate) {
    if (to < from) {
        throw CommonDomainError("INVALID_ATTENDANCE_PERIOD", Messages.InvalidAttendancePeriod.localize())
    }
    if (from.daysUntil(to) + 1 > MAX_ATTENDANCE_PERIOD_DAYS) {
        throw CommonDomainError("ATTENDANCE_PERIOD_TOO_LONG", Messages.AttendancePeriodTooLong.localize())
    }
}
