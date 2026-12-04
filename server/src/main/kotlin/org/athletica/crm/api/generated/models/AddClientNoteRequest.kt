package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.clientnotes.ClientNoteText
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class AddClientNoteRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("text")
    val text: ClientNoteText,
)
