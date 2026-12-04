package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class EmployeeListItem(
    @SerialName("id")
    val id: EmployeeId,
    @SerialName("name")
    val name: String,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
    @SerialName("isOwner")
    val isOwner: Boolean,
    @SerialName("status")
    val status: EmployeeAccessStatus,
    @SerialName("lastSeenAt")
    val lastSeenAt: Instant? = null,
    @SerialName("online")
    val online: Boolean = false,
    @SerialName("joinedAt")
    val joinedAt: Instant,
    @SerialName("roles")
    val roles: List<EmployeeRole>,
    @SerialName("phoneNo")
    val phoneNo: String? = null,
    @SerialName("email")
    val email: String? = null,
)
