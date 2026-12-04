package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LeadSourceId

@Serializable
data class DeleteLeadSourceRequest(
    @SerialName("ids")
    val ids: List<LeadSourceId>,
)
