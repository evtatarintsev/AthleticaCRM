package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class AssistantDraftStatus {
    @SerialName("pending")
    PENDING,
    @SerialName("executed")
    EXECUTED,
    @SerialName("superseded")
    SUPERSEDED,
}
