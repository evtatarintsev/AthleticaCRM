package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
@SerialName("client_draft")
data class AssistantBlockClientDraft(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("payload")
    val payload: AssistantClientPayload,
    @SerialName("status")
    val status: AssistantDraftStatus,
) : AssistantBlock
