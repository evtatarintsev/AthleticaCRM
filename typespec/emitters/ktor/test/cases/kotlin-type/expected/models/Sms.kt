package models

import kotlinx.serialization.*

@Serializable
@SerialName("sms")
data class Sms(
    @SerialName("phone")
    val phone: String,
) : Channel
