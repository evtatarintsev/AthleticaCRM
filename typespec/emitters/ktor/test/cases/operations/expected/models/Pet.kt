package models

import kotlinx.serialization.*

@Serializable
data class Pet(
    @SerialName("id")
    val id: Long,
    @SerialName("name")
    val name: String,
)
