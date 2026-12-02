package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class GroupAttendanceRowSchema(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("name")
    val name: String,
    @SerialName("presentCount")
    val presentCount: Int,
    @SerialName("absentCount")
    val absentCount: Int,
    @SerialName("marks")
    val marks: List<AttendanceMarkSchema>,
)
