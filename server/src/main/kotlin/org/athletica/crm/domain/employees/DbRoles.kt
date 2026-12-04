package org.athletica.crm.domain.employees

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.core.permissions.requireManageEmployees
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asStringOrNull
import org.athletica.crm.storage.asUuid
import kotlin.collections.component1
import kotlin.collections.component2
import kotlin.uuid.Uuid

class DbRoles : Roles {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun new(role: EmployeeRole) {
        requireManageEmployees()
        tr.sql("INSERT INTO roles (id, org_id, name) VALUES (:id, :orgId, :name)")
            .bind("id", role.id)
            .bind("orgId", ctx.orgId)
            .bind("name", role.name.value)
            .onViolation("roles_pkey") { CommonDomainError("ROLE_ALREADY_EXISTS", "Роль с таким идентификатором уже существует") }
            .execute()
        role.permissions.forEach { permission ->
            tr.sql("INSERT INTO role_permissions (role_id, permission_key) VALUES (:roleId, :key)")
                .bind("roleId", role.id)
                .bind("key", permission.name)
                .execute()
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun update(role: EmployeeRole) {
        requireManageEmployees()
        val updated =
            tr.sql("UPDATE roles SET name = :name WHERE id = :id AND org_id = :orgId")
                .bind("id", role.id)
                .bind("orgId", ctx.orgId)
                .bind("name", role.name.value)
                .execute()
        ensure(updated > 0L) { CommonDomainError("ROLE_NOT_FOUND", "Роль не найдена") }
        tr.sql("DELETE FROM role_permissions WHERE role_id = :roleId")
            .bind("roleId", role.id)
            .execute()
        role.permissions.forEach { permission ->
            tr.sql("INSERT INTO role_permissions (role_id, permission_key) VALUES (:roleId, :key)")
                .bind("roleId", role.id)
                .bind("key", permission.name)
                .execute()
        }
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun list(): List<EmployeeRole> = load(null)

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun byIds(ids: List<Uuid>): List<EmployeeRole> = if (ids.isEmpty()) emptyList() else load(ids)

    context(ctx: RequestContext, tr: Transaction)
    private suspend fun load(ids: List<Uuid>?): List<EmployeeRole> =
        tr
            .sql(
                """
                SELECT r.id, r.name, rp.permission_key
                FROM roles r
                LEFT JOIN role_permissions rp ON rp.role_id = r.id
                WHERE r.org_id = :orgId
                """.trimIndent() + if (ids == null) "" else " AND r.id = ANY(:ids)",
            )
            .bind("orgId", ctx.orgId)
            .let { query -> if (ids == null) query else query.bind("ids", ids) }
            .list { row ->
                Triple(
                    row.asUuid("id"),
                    row.asString("name"),
                    row.asStringOrNull("permission_key"),
                )
            }
            .groupBy({ it.first }, { it.second to it.third })
            .map { (roleId, rows) ->
                EmployeeRole(
                    id = roleId,
                    name = NonBlankName.from(rows.first().first),
                    permissions =
                        rows
                            .mapNotNull { it.second }
                            .map { UserPermission.valueOf(it) }
                            .toSet(),
                )
            }
}
