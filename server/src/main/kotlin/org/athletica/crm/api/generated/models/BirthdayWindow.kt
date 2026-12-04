package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class BirthdayWindow {
    @SerialName("TODAY")
    TODAY,
    @SerialName("TOMORROW")
    TOMORROW,
    @SerialName("WEEK")
    WEEK,
}
