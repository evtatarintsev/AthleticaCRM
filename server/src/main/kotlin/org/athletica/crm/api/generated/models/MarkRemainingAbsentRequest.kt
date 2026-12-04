package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AttendanceLabelId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class MarkRemainingAbsentRequest(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("labelId")
    val labelId: AttendanceLabelId,
)
