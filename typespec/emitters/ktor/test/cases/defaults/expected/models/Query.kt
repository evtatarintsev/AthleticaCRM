package models

import kotlinx.serialization.*

@Serializable
data class Query(
    @SerialName("name")
    val name: String? = null,
    @SerialName("note")
    val note: String = "",
    @SerialName("archived")
    val archived: Boolean = false,
    @SerialName("ratio")
    val ratio: Double = 1.0,
    @SerialName("sort")
    val sort: Sort = Sort.desc,
    @SerialName("tags")
    val tags: List<String> = emptyList(),
    @SerialName("columns")
    val columns: List<String> = listOf("a", "b"),
    @SerialName("mapping")
    val mapping: Map<String, String> = emptyMap(),
    @SerialName("paging")
    val paging: Paging = Paging(),
    @SerialName("plain")
    val plain: String? = null,
)
