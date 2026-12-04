package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ConfirmEmailResponse(
    @SerialName("status")
    val status: EmailConfirmationStatus,
)
