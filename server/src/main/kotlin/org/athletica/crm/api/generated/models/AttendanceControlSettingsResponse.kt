package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AttendanceControlSettingsResponse(
    @SerialName("overdueTaskEnabled")
    val overdueTaskEnabled: Boolean,
    @SerialName("overdueTaskDelayMinutes")
    val overdueTaskDelayMinutes: Int,
)
