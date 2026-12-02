package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.clientnotes.ClientNoteText
import org.athletica.crm.core.entityids.ClientNoteId

@Serializable
data class ClientNoteSchema(
    @SerialName("id")
    val id: ClientNoteId,
    @SerialName("text")
    val text: ClientNoteText,
    @SerialName("author")
    val author: PerformedBy,
    @SerialName("createdAt")
    val createdAt: Instant,
    @SerialName("updatedAt")
    val updatedAt: Instant?,
)
