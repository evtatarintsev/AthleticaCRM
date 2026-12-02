package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LeadSourceId

@Serializable
data class ClientImportCommitResponseCreatedLeadSource(
    @SerialName("id")
    val id: LeadSourceId,
    @SerialName("name")
    val name: String,
)
