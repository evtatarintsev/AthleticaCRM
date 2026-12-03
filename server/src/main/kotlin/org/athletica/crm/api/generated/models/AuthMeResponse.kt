package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.permissions.UserPermission

@Serializable
data class AuthMeResponse(
    @SerialName("id")
    val id: UserId,
    @SerialName("employeeId")
    val employeeId: EmployeeId,
    @SerialName("username")
    val username: String,
    @SerialName("name")
    val name: String,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
    @SerialName("orgInfo")
    val orgInfo: OrgInfo,
    @SerialName("currentBranch")
    val currentBranch: BranchDetailResponse,
    @SerialName("permissions")
    val permissions: List<UserPermission> = emptyList(),
    @SerialName("emailVerificationPending")
    val emailVerificationPending: Boolean = false,
    @SerialName("demo")
    val demo: Boolean = false,
    @SerialName("isOwner")
    val isOwner: Boolean = false,
)
