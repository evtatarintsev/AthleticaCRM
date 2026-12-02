package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.permissions.UserPermission

@Serializable
data class UpdateEmployeeRequest(
    @SerialName("id")
    val id: EmployeeId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("phoneNo")
    val phoneNo: String? = null,
    @SerialName("email")
    val email: String? = null,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
    @SerialName("roleIds")
    val roleIds: List<Uuid> = emptyList(),
    @SerialName("grantedPermissions")
    val grantedPermissions: List<UserPermission> = emptyList(),
    @SerialName("revokedPermissions")
    val revokedPermissions: List<UserPermission> = emptyList(),
    @SerialName("allBranchesAccess")
    val allBranchesAccess: Boolean = true,
    @SerialName("branchIds")
    val branchIds: List<BranchId> = emptyList(),
)
