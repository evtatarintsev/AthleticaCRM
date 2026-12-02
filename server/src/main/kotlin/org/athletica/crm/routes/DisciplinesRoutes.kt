package org.athletica.crm.routes

import io.ktor.server.routing.route
import org.athletica.crm.api.generated.models.CreateDisciplineRequest
import org.athletica.crm.api.generated.models.DeleteDisciplineRequest
import org.athletica.crm.api.generated.models.DisciplineDetailResponse
import org.athletica.crm.api.generated.models.DisciplineListResponse
import org.athletica.crm.api.generated.models.UpdateDisciplineRequest
import org.athletica.crm.domain.discipline.Disciplines
import org.athletica.crm.storage.Database

context(db: Database)
fun RouteWithContext.disciplinesRoutes(disciplines: Disciplines) {
    route("/disciplines") {
        get<Unit, DisciplineListResponse>("/list") {
            db.transaction {
                disciplines.list()
                    .map { DisciplineDetailResponse(id = it.id, name = it.name) }
                    .let { DisciplineListResponse(it) }
            }
        }

        post<CreateDisciplineRequest, Unit>("/create") { request ->
            db.transaction {
                disciplines.new(request.id, request.name).save()
            }
        }

        post<UpdateDisciplineRequest, Unit>("/update") { request ->
            db.transaction {
                disciplines.byId(request.id).withNew(name = request.name).save()
            }
        }

        post<DeleteDisciplineRequest, Unit>("/delete") { request ->
            db.transaction {
                disciplines.byIds(request.ids).forEach { it.delete() }
            }
        }
    }
}
