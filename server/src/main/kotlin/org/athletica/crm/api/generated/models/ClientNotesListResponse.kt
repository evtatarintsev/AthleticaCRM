package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientNotesListResponse(
    @SerialName("notes")
    val notes: List<ClientNoteSchema>,
)
