package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SessionDebitPreviewResponse(
    @SerialName("participants")
    val participants: List<ParticipantDebitSchema>,
)
