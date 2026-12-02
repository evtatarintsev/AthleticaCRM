package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UserId

@Serializable
data class AuditLogListRequest(
    @SerialName("page")
    val page: Int = 0,
    @SerialName("pageSize")
    val pageSize: Int = 50,
    @SerialName("actionType")
    val actionType: String? = null,
    @SerialName("userId")
    val userId: UserId? = null,
    @SerialName("entityType")
    val entityType: String? = null,
    @SerialName("from")
    val from: String? = null,
    @SerialName("to")
    val to: String? = null,
)
