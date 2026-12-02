package models

import kotlinx.serialization.*

/** Client level. */
@Serializable
enum class Level {
    /** Beginner. */
    @SerialName("LOW")
    LOW,
    @SerialName("HIGH")
    HIGH,
}
