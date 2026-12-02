package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.Gender
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.money.Money

@Serializable
data class ClientDetailResponse(
    @SerialName("id")
    val id: ClientId,
    @SerialName("name")
    val name: String,
    @SerialName("createdAt")
    val createdAt: Instant,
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
    @SerialName("docs")
    val docs: List<ClientDoc>,
    @SerialName("leadSourceId")
    val leadSourceId: LeadSourceId? = null,
    @SerialName("customFields")
    val customFields: List<CustomFieldValue> = emptyList(),
    @SerialName("contacts")
    val contacts: List<ClientContactSchema> = emptyList(),
    @SerialName("state")
    val state: ClientState = ClientState.ACTIVE,
    @SerialName("medicalCertificate")
    val medicalCertificate: MedicalCertificateSchema? = null,
)
