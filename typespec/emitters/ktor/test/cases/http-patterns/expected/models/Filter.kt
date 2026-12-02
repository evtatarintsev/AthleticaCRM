package models

import kotlinx.serialization.*

@Serializable
enum class Filter {
    @SerialName("ALL")
    ALL,
    @SerialName("UNREAD")
    UNREAD,
}
