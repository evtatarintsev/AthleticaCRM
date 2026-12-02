package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.Gender
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class CreateClientRequest(
    @SerialName("id")
    val id: ClientId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
    @SerialName("birthday")
    val birthday: LocalDate? = null,
    @SerialName("gender")
    val gender: Gender,
    @SerialName("leadSourceId")
    val leadSourceId: LeadSourceId? = null,
    @SerialName("customFields")
    val customFields: List<CustomFieldValue> = emptyList(),
    @SerialName("contacts")
    val contacts: List<ClientContactInput> = emptyList(),
)
