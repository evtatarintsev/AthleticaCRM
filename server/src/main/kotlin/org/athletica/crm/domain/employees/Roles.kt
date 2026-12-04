package org.athletica.crm.domain.employees

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.storage.Transaction
import kotlin.uuid.Uuid

/** Каталог ролей организации; создание и изменение ролей — только владельцу (`PERMISSION_DENIED`). */
interface Roles {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun new(role: EmployeeRole)

    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun update(role: EmployeeRole)

    context(ctx: RequestContext, tr: Transaction)
    suspend fun list(): List<EmployeeRole>

    context(ctx: RequestContext, tr: Transaction)
    suspend fun byIds(ids: List<Uuid>): List<EmployeeRole>
}

data class EmployeeRole(
    val id: Uuid,
    val name: NonBlankName,
    val permissions: Set<UserPermission>,
)

context(ctx: RequestContext, tr: Transaction)
internal suspend fun Roles.resolve(selection: EmployeePermissionSelection): EmployeePermission {
    val ids = selection.roleIds.distinct()
    val roles = byIds(ids)
    ensure(roles.size == ids.size) { CommonDomainError("ROLE_NOT_FOUND", "Роль не найдена") }
    return EmployeePermission(roles, selection.grantedPermissions, selection.revokedPermissions)
}
