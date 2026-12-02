package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.customfields.CustomFieldKey

@Serializable
@SerialName("custom_field")
data class ImportTargetCustomField(
    @SerialName("key")
    val key: CustomFieldKey,
) : ImportTarget
