package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName

@Serializable
@SerialName("create_new")
data class LeadSourceActionCreateNew(
    @SerialName("name")
    val name: NonBlankName,
) : LeadSourceAction
