package models

import kotlinx.serialization.*

@Serializable
data class Pet(
    @SerialName("id")
    val id: Long,
    @SerialName("name")
    val name: String,
    @SerialName("tag")
    val tag: String? = null,
    @SerialName("nickname")
    val nickname: String?,
    @SerialName("tags")
    val tags: List<String>,
    @SerialName("attributes")
    val attributes: Map<String, Int>,
)
