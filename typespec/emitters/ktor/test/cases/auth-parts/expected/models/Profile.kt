package models

import kotlinx.serialization.*

@Serializable
data class Profile(
    @SerialName("name")
    val name: String,
)
