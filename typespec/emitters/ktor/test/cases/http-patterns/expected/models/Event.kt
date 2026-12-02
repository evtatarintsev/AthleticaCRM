package models

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import kotlinx.serialization.json.JsonElement

@Serializable
data class Event(
    @SerialName("day")
    val day: LocalDate,
    @SerialName("at")
    val at: Instant,
    @SerialName("time")
    val time: LocalTime,
    @SerialName("payload")
    val payload: JsonElement,
)
