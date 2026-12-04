package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.EmployeesApi
import org.athletica.crm.api.generated.RolesApi
import org.athletica.crm.api.generated.models.BlockEmployeeRequest
import org.athletica.crm.api.generated.models.CreateEmployeeRequest
import org.athletica.crm.api.generated.models.CreateRoleRequest
import org.athletica.crm.api.generated.models.EmployeeAccessStatus
import org.athletica.crm.api.generated.models.EmployeeDetailResponse
import org.athletica.crm.api.generated.models.EmployeeListItem
import org.athletica.crm.api.generated.models.EmployeeListResponse
import org.athletica.crm.api.generated.models.EmployeeRole
import org.athletica.crm.api.generated.models.RoleItem
import org.athletica.crm.api.generated.models.RoleListResponse
import org.athletica.crm.api.generated.models.SendEmployeeAccessRequest
import org.athletica.crm.api.generated.models.SessionListResponse
import org.athletica.crm.api.generated.models.TerminateEmployeeSessionRequest
import org.athletica.crm.api.generated.models.UnblockEmployeeRequest
import org.athletica.crm.api.generated.models.UpdateEmployeeRequest
import org.athletica.crm.api.generated.models.UpdateRoleRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.toEmailAddress
import org.athletica.crm.domain.employees.Employee
import org.athletica.crm.domain.employees.EmployeeBranchAccess
import org.athletica.crm.domain.employees.EmployeePermissionSelection
import org.athletica.crm.domain.employees.Employees
import org.athletica.crm.domain.employees.Roles
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.auth.SessionListQuery
import org.athletica.crm.read.employees.EmployeeDetailQuery
import org.athletica.crm.read.employees.EmployeeListQuery
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.storage.Database
import kotlin.time.Clock
import org.athletica.crm.domain.employees.EmployeeRole as DomainEmployeeRole

/** Реализация [EmployeesApi]: сотрудники организации, их доступ и сессии. */
context(db: Database, jwtConfig: JwtConfig, clock: Clock)
fun employeesApi(
    employees: Employees,
    views: ReadViews,
): EmployeesApi =
    object : EmployeesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): EmployeeListResponse = db.transaction { views.employeeList.list(EmployeeListQuery(clock.now())) }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, id: EmployeeId): EmployeeDetailResponse = db.transaction { views.employeeDetail.byId(EmployeeDetailQuery(id, clock.now())) }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateEmployeeRequest): EmployeeListItem =
            db.transaction {
                employees
                    .new(
                        id = body.id,
                        name = body.name,
                        phoneNo = body.phoneNo,
                        email = body.email?.toEmailAddress(),
                        avatarId = body.avatarId,
                        permissions = EmployeePermissionSelection(body.roleIds, body.grantedPermissions.toSet(), body.revokedPermissions.toSet()),
                        availableBranches = body.toAvailableBranches(),
                    ).toListItem()
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateEmployeeRequest) {
            db.transaction {
                employees
                    .byId(body.id)
                    .withNew(
                        newName = body.name,
                        newPhoneNo = body.phoneNo,
                        newEmail = body.email?.toEmailAddress(),
                        newAvatarId = body.avatarId,
                        newPermissions = EmployeePermissionSelection(body.roleIds, body.grantedPermissions.toSet(), body.revokedPermissions.toSet()),
                        newAvailableBranches = body.toAvailableBranches(),
                    ).save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun sendAccess(call: RoutingCall, body: SendEmployeeAccessRequest) {
            db.transaction { employees.byId(body.employeeId).invite(body.email.toEmailAddress(), body.password) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun block(call: RoutingCall, body: BlockEmployeeRequest) {
            db.transaction { employees.byId(body.employeeId).block() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun unblock(call: RoutingCall, body: UnblockEmployeeRequest) {
            db.transaction { employees.byId(body.employeeId).unblock() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessions(call: RoutingCall, employeeId: EmployeeId): SessionListResponse = db.transaction { views.sessionList.list(SessionListQuery(employeeId, jwtConfig.now(), jwtConfig.refreshTokenTtl)) }

        context(ctx: EmployeeRequestContext)
        override suspend fun sessionsTerminate(call: RoutingCall, body: TerminateEmployeeSessionRequest) {
            db.transaction { employees.byId(body.employeeId).terminateSession(body.sessionId) }
        }
    }

/** Реализация [RolesApi]: роли сотрудников организации. */
context(db: Database)
fun rolesApi(roles: Roles): RolesApi =
    object : RolesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): RoleListResponse =
            db
                .transaction { roles.list() }
                .let { roles -> RoleListResponse(roles.map { RoleItem(it.id, it.name.value, it.permissions.toList()) }) }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateRoleRequest): RoleItem {
            db.transaction { roles.new(DomainEmployeeRole(body.id, body.name, body.permissions.toSet())) }
            return RoleItem(body.id, body.name.value, body.permissions)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateRoleRequest): RoleItem {
            db.transaction { roles.update(DomainEmployeeRole(body.id, body.name, body.permissions.toSet())) }
            return RoleItem(body.id, body.name.value, body.permissions)
        }
    }

/** Собирает элемент списка из только что созданного сотрудника с контактами: логин ещё не выдан, активности нет. */
private fun Employee.toListItem() =
    EmployeeListItem(
        id = id,
        name = name,
        avatarId = avatarId,
        isOwner = isOwner,
        status = EmployeeAccessStatus.NO_ACCESS,
        joinedAt = joinedAt,
        roles = roles.map { role -> EmployeeRole(role.id, role.name.value) },
        phoneNo = phoneNo,
        email = email?.value,
    )

/** Конвертирует [CreateEmployeeRequest] в доменный [EmployeeBranchAccess]. */
private fun CreateEmployeeRequest.toAvailableBranches(): EmployeeBranchAccess = if (allBranchesAccess) EmployeeBranchAccess.All else EmployeeBranchAccess.Selected(branchIds)

/** Конвертирует [UpdateEmployeeRequest] в доменный [EmployeeBranchAccess]. */
private fun UpdateEmployeeRequest.toAvailableBranches(): EmployeeBranchAccess = if (allBranchesAccess) EmployeeBranchAccess.All else EmployeeBranchAccess.Selected(branchIds)
