package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LeadSourceId

@Serializable
@SerialName("use_existing")
data class LeadSourceActionUseExisting(
    @SerialName("id")
    val id: LeadSourceId,
) : LeadSourceAction
