package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.BranchesApi
import org.athletica.crm.api.generated.models.BranchCreateRequest
import org.athletica.crm.api.generated.models.BranchDetailResponse
import org.athletica.crm.api.generated.models.BranchListResponse
import org.athletica.crm.api.generated.models.BranchUpdateRequest
import org.athletica.crm.api.generated.models.DeleteBranchRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.branch.Branches
import org.athletica.crm.storage.Database

/** Реализация [BranchesApi]: филиалы организации. */
context(db: Database)
fun branchesApi(branches: Branches): BranchesApi =
    object : BranchesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): BranchListResponse =
            db.transaction {
                branches
                    .list()
                    .map { BranchDetailResponse(id = it.id, name = it.name) }
                    .let { BranchListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: BranchCreateRequest) {
            db.transaction { branches.new(body.id, body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: BranchUpdateRequest) {
            db.transaction { branches.byId(body.id).withNew(name = body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteBranchRequest) {
            db.transaction { branches.byIds(body.ids).forEach { it.delete() } }
        }
    }
