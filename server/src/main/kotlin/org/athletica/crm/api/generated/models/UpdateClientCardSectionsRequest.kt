package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class UpdateClientCardSectionsRequest(
    @SerialName("tasks")
    val tasks: Boolean,
    @SerialName("notes")
    val notes: Boolean,
    @SerialName("chat")
    val chat: Boolean,
    @SerialName("documents")
    val documents: Boolean,
)
