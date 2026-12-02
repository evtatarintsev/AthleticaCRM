package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class UpdateAttendanceControlSettingsRequest(
    @SerialName("overdueTaskEnabled")
    val overdueTaskEnabled: Boolean,
    @SerialName("overdueTaskDelayMinutes")
    val overdueTaskDelayMinutes: Int,
)
