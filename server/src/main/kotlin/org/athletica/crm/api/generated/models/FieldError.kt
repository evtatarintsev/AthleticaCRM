package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class FieldError(
    @SerialName("name")
    val name: String,
    @SerialName("error")
    val error: String,
)
