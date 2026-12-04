package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AuditLogListResponse(
    @SerialName("items")
    val items: List<AuditLogItem>,
    @SerialName("total")
    val total: Long,
    @SerialName("page")
    val page: Int,
    @SerialName("pageSize")
    val pageSize: Int,
)
