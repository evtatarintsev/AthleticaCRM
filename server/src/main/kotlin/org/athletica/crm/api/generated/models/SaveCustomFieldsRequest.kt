package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.customfields.CustomFieldDefinition

@Serializable
data class SaveCustomFieldsRequest(
    @SerialName("entityType")
    val entityType: String,
    @SerialName("fields")
    val fields: List<CustomFieldDefinition>,
)
