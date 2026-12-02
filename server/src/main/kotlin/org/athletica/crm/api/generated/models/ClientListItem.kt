package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.Gender
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.money.Money

@Serializable
data class ClientListItem(
    @SerialName("id")
    val id: ClientId,
    @SerialName("name")
    val name: String,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
    @SerialName("birthday")
    val birthday: LocalDate? = null,
    @SerialName("gender")
    val gender: Gender,
    @SerialName("groups")
    val groups: List<ClientGroup>,
    @SerialName("balance")
    val balance: Money,
    @SerialName("customFields")
    val customFields: List<CustomFieldValue> = emptyList(),
    @SerialName("contacts")
    val contacts: List<ClientContactSchema> = emptyList(),
    @SerialName("state")
    val state: ClientState = ClientState.ACTIVE,
    @SerialName("memberships")
    val memberships: List<ClientListMembership>,
    @SerialName("unpaidSessions")
    val unpaidSessions: Int,
    @SerialName("medicalCertificate")
    val medicalCertificate: MedicalCertificateStateSchema? = null,
    @SerialName("medicalCertificatePending")
    val medicalCertificatePending: Boolean = false,
)
