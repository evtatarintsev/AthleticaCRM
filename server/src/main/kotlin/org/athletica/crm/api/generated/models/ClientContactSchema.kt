package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.contacts.ContactType
import org.athletica.crm.core.entityids.ClientContactId

@Serializable
data class ClientContactSchema(
    @SerialName("id")
    val id: ClientContactId,
    @SerialName("type")
    val type: ContactType,
    @SerialName("value")
    val value: String,
    @SerialName("label")
    val label: String?,
    @SerialName("isPrimary")
    val isPrimary: Boolean,
)
