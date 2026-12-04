package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ErrorResponse(
    @SerialName("code")
    val code: String,
    @SerialName("message")
    val message: String,
    @SerialName("fields")
    val fields: List<FieldError>? = null,
)
