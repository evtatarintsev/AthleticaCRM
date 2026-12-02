package models

import kotlinx.serialization.*

@Serializable
data class Item(
    @SerialName("id")
    val id: Id,
    @SerialName("status")
    val status: Status,
)
