package models

import kotlinx.serialization.*

/**
 * A client of the club.
 * Archived clients are hidden from lists.
 */
@Serializable
data class Client(
    /** Full name. */
    @SerialName("name")
    val name: String,
    /** Comment with *\/ inside */
    @SerialName("note")
    val note: String? = null,
)
