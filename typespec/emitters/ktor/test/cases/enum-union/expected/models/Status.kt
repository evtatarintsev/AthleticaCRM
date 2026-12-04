package models

import kotlinx.serialization.*

@Serializable
enum class Status {
    @SerialName("Active")
    Active,
    @SerialName("inactive")
    Inactive,
}
