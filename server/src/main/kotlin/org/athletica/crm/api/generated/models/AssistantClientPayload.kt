package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.Gender
import org.athletica.crm.core.customfields.CustomFieldValue

@Serializable
data class AssistantClientPayload(
    @SerialName("name")
    val name: String,
    @SerialName("gender")
    val gender: Gender,
    @SerialName("birthday")
    val birthday: LocalDate? = null,
    @SerialName("contacts")
    val contacts: List<ClientContactInput> = emptyList(),
    @SerialName("customFields")
    val customFields: List<CustomFieldValue> = emptyList(),
    @SerialName("customFieldLabels")
    val customFieldLabels: Map<String, String> = emptyMap(),
)
