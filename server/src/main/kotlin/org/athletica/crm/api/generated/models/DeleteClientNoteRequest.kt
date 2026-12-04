package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientNoteId

@Serializable
data class DeleteClientNoteRequest(
    @SerialName("noteId")
    val noteId: ClientNoteId,
)
