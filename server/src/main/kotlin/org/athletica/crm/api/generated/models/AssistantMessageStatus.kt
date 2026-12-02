package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class AssistantMessageStatus {
    @SerialName("processing")
    PROCESSING,
    @SerialName("completed")
    COMPLETED,
    @SerialName("failed")
    FAILED,
}
