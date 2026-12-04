package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class GroupSessionAttendanceSchema(
    @SerialName("present")
    val present: Int,
    @SerialName("total")
    val total: Int,
)
