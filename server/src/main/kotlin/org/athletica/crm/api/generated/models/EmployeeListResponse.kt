package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class EmployeeListResponse(
    @SerialName("employees")
    val employees: List<EmployeeListItem>,
    @SerialName("total")
    val total: Int,
)
