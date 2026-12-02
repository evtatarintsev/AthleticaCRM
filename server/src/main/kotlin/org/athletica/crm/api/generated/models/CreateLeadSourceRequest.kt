package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.LeadSourceId

@Serializable
data class CreateLeadSourceRequest(
    @SerialName("id")
    val id: LeadSourceId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("description")
    val description: String = "",
)
