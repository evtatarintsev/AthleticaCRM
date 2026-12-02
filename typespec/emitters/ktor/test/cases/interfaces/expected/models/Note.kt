package models

import kotlinx.serialization.*

@Serializable
data class Note(
    @SerialName("text")
    val text: String,
)
