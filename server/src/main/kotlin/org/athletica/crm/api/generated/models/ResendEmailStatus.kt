package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ResendEmailStatus {
    @SerialName("queued")
    QUEUED,
    @SerialName("already_confirmed")
    ALREADY_CONFIRMED,
    @SerialName("rate_limited")
    RATE_LIMITED,
}
