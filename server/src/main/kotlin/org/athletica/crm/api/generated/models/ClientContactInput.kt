package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.contacts.ContactType

@Serializable
data class ClientContactInput(
    @SerialName("type")
    val type: ContactType,
    @SerialName("value")
    val value: String,
    @SerialName("label")
    val label: String? = null,
    @SerialName("isPrimary")
    val isPrimary: Boolean = false,
)
