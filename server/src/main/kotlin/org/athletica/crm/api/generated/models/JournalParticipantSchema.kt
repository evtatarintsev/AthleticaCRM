package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.attendance.ParticipationKind
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class JournalParticipantSchema(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("name")
    val name: String,
    @SerialName("kind")
    val kind: ParticipationKind,
    @SerialName("presence")
    val presence: AttendancePresence?,
    @SerialName("labels")
    val labels: List<AttendanceLabelSchema>,
    @SerialName("absenceNotice")
    val absenceNotice: JournalAbsenceNoticeSchema?,
)
