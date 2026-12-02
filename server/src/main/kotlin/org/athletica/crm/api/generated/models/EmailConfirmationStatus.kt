package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class EmailConfirmationStatus {
    @SerialName("confirmed")
    CONFIRMED,
    @SerialName("already_confirmed")
    ALREADY_CONFIRMED,
}
