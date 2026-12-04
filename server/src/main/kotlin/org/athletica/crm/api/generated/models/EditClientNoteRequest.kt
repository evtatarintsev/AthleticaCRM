package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.clientnotes.ClientNoteText
import org.athletica.crm.core.entityids.ClientNoteId

@Serializable
data class EditClientNoteRequest(
    @SerialName("noteId")
    val noteId: ClientNoteId,
    @SerialName("text")
    val text: ClientNoteText,
)
