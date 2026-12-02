package models

import kotlinx.serialization.*

@Serializable
data class ErrorResponse(
    @SerialName("code")
    val code: String,
)
