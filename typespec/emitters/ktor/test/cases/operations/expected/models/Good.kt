package models

import kotlinx.serialization.*

@Serializable
data class Good(
    @SerialName("sku")
    val sku: String,
)
