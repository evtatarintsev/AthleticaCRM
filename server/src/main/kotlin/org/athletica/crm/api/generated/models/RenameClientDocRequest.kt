package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class RenameClientDocRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("docId")
    val docId: ClientDocId,
    @SerialName("name")
    val name: String,
)
