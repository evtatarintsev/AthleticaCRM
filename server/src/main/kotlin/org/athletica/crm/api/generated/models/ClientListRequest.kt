package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.DateRange
import org.athletica.crm.core.Gender
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class ClientListRequest(
    @SerialName("name")
    val name: String? = null,
    @SerialName("archived")
    val archived: Boolean = false,
    @SerialName("limit")
    val limit: Int = 50,
    @SerialName("offset")
    val offset: Int = 0,
    @SerialName("sortField")
    val sortField: ClientSortField = ClientSortField.NAME,
    @SerialName("sortDirection")
    val sortDirection: SortDirectionSchema = SortDirectionSchema.Asc,
    @SerialName("gender")
    val gender: Gender? = null,
    @SerialName("hasDebt")
    val hasDebt: Boolean = false,
    @SerialName("noGroup")
    val noGroup: Boolean = false,
    @SerialName("groupId")
    val groupId: GroupId? = null,
    @SerialName("birthday")
    val birthday: DateRange? = null,
    @SerialName("sort")
    val sort: List<ClientSort>? = null,
    @SerialName("medicalCertificate")
    val medicalCertificate: MedicalCertificateFilter? = null,
)
