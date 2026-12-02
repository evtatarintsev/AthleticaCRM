package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class AssistantImportRowStatus {
    @SerialName("ready")
    READY,
    @SerialName("exists")
    EXISTS,
    @SerialName("duplicate_in_file")
    DUPLICATE_IN_FILE,
    @SerialName("possible_duplicate")
    POSSIBLE_DUPLICATE,
    @SerialName("error")
    ERROR,
}
