package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.TimeZoneId

@Serializable
data class UpdateOrgSettingsRequest(
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("timezone")
    val timezone: TimeZoneId,
)
