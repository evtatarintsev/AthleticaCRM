package models

import kotlinx.serialization.*

@Serializable
enum class Sort {
    @SerialName("asc")
    asc,
    @SerialName("desc")
    desc,
}
