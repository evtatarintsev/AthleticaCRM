package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.TariffsApi
import org.athletica.crm.api.generated.models.ArchiveTariffPlanRequest
import org.athletica.crm.api.generated.models.CreateTariffPlanRequest
import org.athletica.crm.api.generated.models.TariffPlanListRequest
import org.athletica.crm.api.generated.models.TariffPlanListResponse
import org.athletica.crm.api.generated.models.TariffPlanSchema
import org.athletica.crm.api.generated.models.UpdateTariffPlanRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.tariffs.TariffPlan
import org.athletica.crm.domain.tariffs.TariffPlans
import org.athletica.crm.storage.Database

/** Реализация [TariffsApi]: каталог тарифных планов абонементов. */
context(db: Database)
fun tariffsApi(tariffs: TariffPlans): TariffsApi =
    object : TariffsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: TariffPlanListRequest): TariffPlanListResponse =
            db.transaction {
                tariffs
                    .list(body.includeArchived)
                    .map { it.toSchema() }
                    .let { TariffPlanListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateTariffPlanRequest) {
            db.transaction {
                tariffs
                    .new(
                        id = body.id,
                        name = body.name,
                        sessions = body.sessions,
                        durationValue = body.durationValue,
                        durationUnit = body.durationUnit,
                        price = body.price,
                    ).save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateTariffPlanRequest) {
            db.transaction {
                tariffs
                    .byId(body.id)
                    .withNew(
                        name = body.name,
                        sessions = body.sessions,
                        durationValue = body.durationValue,
                        durationUnit = body.durationUnit,
                        price = body.price,
                    ).save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun archive(call: RoutingCall, body: ArchiveTariffPlanRequest) {
            db.transaction {
                val tariff = tariffs.byId(body.id)
                if (body.archived) {
                    tariff.archive()
                } else {
                    tariff.unarchive()
                }
            }
        }
    }

/** Преобразует доменный тариф в схему ответа. */
private fun TariffPlan.toSchema() =
    TariffPlanSchema(
        id = id,
        name = name,
        sessions = sessions,
        durationValue = durationValue,
        durationUnit = durationUnit,
        price = price,
        archived = archived,
    )
