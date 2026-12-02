package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ConfirmEmailRequest(
    @SerialName("token")
    val token: String,
)
