package models

import kotlinx.serialization.*

@Serializable
@SerialName("sms")
data class ChangeSms(
    @SerialName("phone")
    val phone: String,
) : Change
