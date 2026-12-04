package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.OrgApi
import org.athletica.crm.api.generated.models.AttendanceControlSettingsResponse
import org.athletica.crm.api.generated.models.ClientCardSectionsResponse
import org.athletica.crm.api.generated.models.MedicalCertificateSettingsResponse
import org.athletica.crm.api.generated.models.OrgSettingsResponse
import org.athletica.crm.api.generated.models.UpdateAttendanceControlSettingsRequest
import org.athletica.crm.api.generated.models.UpdateClientCardSectionsRequest
import org.athletica.crm.api.generated.models.UpdateMedicalCertificateSettingsRequest
import org.athletica.crm.api.generated.models.UpdateOrgSettingsRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.attendancecontrol.AttendanceControl
import org.athletica.crm.domain.attendancecontrol.AttendanceControls
import org.athletica.crm.domain.attendancecontrol.JournalCloseDelay
import org.athletica.crm.domain.clientcard.ClientCardSectionSettings
import org.athletica.crm.domain.clientcard.ClientCardSections
import org.athletica.crm.domain.medicalcertificates.MedicalCertificateSettings
import org.athletica.crm.domain.org.Organization
import org.athletica.crm.domain.org.Organizations
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.medicalcertificates.MedicalCertificateActions

/** Реализация [OrgApi]: настройки организации, карточки клиента, медсправок и контроля посещаемости. */
context(db: Database)
fun orgApi(
    organizations: Organizations,
    attendanceControls: AttendanceControls,
    clientCardSections: ClientCardSectionSettings,
    medicalCertificateSettings: MedicalCertificateSettings,
    medicalCertificates: MedicalCertificateActions,
): OrgApi =
    object : OrgApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun clientCard(call: RoutingCall): ClientCardSectionsResponse = db.transaction { clientCardSections.current().toResponse() }

        context(ctx: EmployeeRequestContext)
        override suspend fun clientCardUpdate(call: RoutingCall, body: UpdateClientCardSectionsRequest): ClientCardSectionsResponse =
            db.transaction {
                clientCardSections
                    .current()
                    .withNew(body.tasks, body.notes, body.chat, body.documents)
                    .apply { save() }
                    .toResponse()
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun settings(call: RoutingCall): OrgSettingsResponse = db.transaction { organizations.current().toResponse() }

        context(ctx: EmployeeRequestContext)
        override suspend fun settingsUpdate(call: RoutingCall, body: UpdateOrgSettingsRequest): OrgSettingsResponse =
            db.transaction {
                organizations
                    .current()
                    .withNew(body.name, body.timezone.value)
                    .apply { save() }
                    .toResponse()
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificates(call: RoutingCall): MedicalCertificateSettingsResponse = db.transaction { MedicalCertificateSettingsResponse(medicalCertificateSettings.enabled()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificatesUpdate(call: RoutingCall, body: UpdateMedicalCertificateSettingsRequest): MedicalCertificateSettingsResponse {
            medicalCertificates.updateSettings(body.enabled)
            return MedicalCertificateSettingsResponse(body.enabled)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun attendanceControl(call: RoutingCall): AttendanceControlSettingsResponse = db.transaction { attendanceControls.current().toResponse() }

        context(ctx: EmployeeRequestContext)
        override suspend fun attendanceControlUpdate(call: RoutingCall, body: UpdateAttendanceControlSettingsRequest): AttendanceControlSettingsResponse {
            val delay = JournalCloseDelay.from(body.overdueTaskDelayMinutes)
            return db.transaction {
                attendanceControls
                    .current()
                    .withNew(body.overdueTaskEnabled, delay)
                    .apply { save() }
                    .toResponse()
            }
        }
    }

/** Ответ с настройками организации. */
fun Organization.toResponse() = OrgSettingsResponse(name, timezone, currency)

/** Ответ с настройками контроля посещаемости. */
fun AttendanceControl.toResponse() = AttendanceControlSettingsResponse(overdueTaskEnabled, overdueTaskDelay.minutes)

/** Ответ с включаемыми разделами карточки клиента. */
fun ClientCardSections.toResponse() = ClientCardSectionsResponse(tasks, notes, chat, documents)
