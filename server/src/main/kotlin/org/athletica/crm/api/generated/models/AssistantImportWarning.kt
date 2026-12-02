package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class AssistantImportWarning {
    @SerialName("uncertain")
    UNCERTAIN,
    @SerialName("contact_dropped")
    CONTACT_DROPPED,
    @SerialName("possible_duplicate")
    POSSIBLE_DUPLICATE,
}
