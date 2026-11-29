package org.athletica.crm.routes

import org.athletica.crm.api.schemas.attendancecontrol.AttendanceControlSettingsResponse
import org.athletica.crm.api.schemas.attendancecontrol.UpdateAttendanceControlSettingsRequest
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateSettingsResponse
import org.athletica.crm.api.schemas.medicalcertificates.UpdateMedicalCertificateSettingsRequest
import org.athletica.crm.api.schemas.org.ClientCardSectionsResponse
import org.athletica.crm.api.schemas.org.OrgSettingsResponse
import org.athletica.crm.api.schemas.org.UpdateClientCardSectionsRequest
import org.athletica.crm.api.schemas.org.UpdateOrgSettingsRequest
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

context(db: Database)
fun RouteWithContext.orgRoutes(
    organizations: Organizations,
    attendanceControls: AttendanceControls,
    clientCardSections: ClientCardSectionSettings,
    medicalCertificateSettings: MedicalCertificateSettings,
    medicalCertificates: MedicalCertificateActions,
) {
    route("/org") {
        get<Unit, ClientCardSectionsResponse>("/client-card") {
            db.transaction { clientCardSections.current().toResponse() }
        }

        post<UpdateClientCardSectionsRequest, ClientCardSectionsResponse>("/client-card/update") { request ->
            db.transaction {
                clientCardSections.current()
                    .withNew(request.tasks, request.notes, request.chat, request.documents)
                    .apply { save() }
                    .toResponse()
            }
        }

        get<Unit, OrgSettingsResponse>("/settings") {
            db.transaction {
                organizations
                    .current()
                    .toResponse()
            }
        }

        post<UpdateOrgSettingsRequest, OrgSettingsResponse>("/settings/update") { request ->
            db.transaction {
                organizations
                    .current()
                    .withNew(request.name, request.timezone)
                    .apply { save() }
                    .toResponse()
            }
        }

        get<Unit, MedicalCertificateSettingsResponse>("/medical-certificates") {
            db.transaction { MedicalCertificateSettingsResponse(medicalCertificateSettings.enabled()) }
        }

        post<UpdateMedicalCertificateSettingsRequest, MedicalCertificateSettingsResponse>("/medical-certificates/update") { request ->
            medicalCertificates.updateSettings(request.enabled)
            MedicalCertificateSettingsResponse(request.enabled)
        }

        get<Unit, AttendanceControlSettingsResponse>("/attendance-control") {
            db.transaction {
                attendanceControls
                    .current()
                    .toResponse()
            }
        }

        post<UpdateAttendanceControlSettingsRequest, AttendanceControlSettingsResponse>("/attendance-control/update") { request ->
            val delay = JournalCloseDelay.from(request.overdueTaskDelayMinutes)
            db.transaction {
                attendanceControls
                    .current()
                    .withNew(request.overdueTaskEnabled, delay)
                    .apply { save() }
                    .toResponse()
            }
        }
    }
}

fun Organization.toResponse() = OrgSettingsResponse(name, timezone, currency)

/** Ответ с настройками контроля посещаемости. */
fun AttendanceControl.toResponse() = AttendanceControlSettingsResponse(overdueTaskEnabled, overdueTaskDelay.minutes)

/** Ответ с включаемыми разделами карточки клиента. */
fun ClientCardSections.toResponse() = ClientCardSectionsResponse(tasks, notes, chat, documents)
