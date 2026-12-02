package models

import kotlinx.serialization.*

@Serializable
data class Paging(
    @SerialName("limit")
    val limit: Int = 50,
    @SerialName("offset")
    val offset: Long = 0L,
)
