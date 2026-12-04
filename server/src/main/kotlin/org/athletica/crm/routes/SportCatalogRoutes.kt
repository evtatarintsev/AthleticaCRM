package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.SportCatalogApi
import org.athletica.crm.api.generated.models.SportCatalogDisciplineSchema
import org.athletica.crm.api.generated.models.SportCatalogNamesSchema
import org.athletica.crm.api.generated.models.SportCatalogResponse
import org.athletica.crm.api.generated.models.SportCatalogSportSchema
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.sportcatalog.CatalogDiscipline
import org.athletica.crm.core.sportcatalog.CatalogNames
import org.athletica.crm.core.sportcatalog.CatalogSport
import org.athletica.crm.core.sportcatalog.SportCatalog

/**
 * Реализация [SportCatalogApi]: каталог видов спорта целиком, со всеми языками и синонимами.
 * Ответ не зависит от организации и языка запроса, поэтому к БД не обращается.
 */
fun sportCatalogApi(): SportCatalogApi =
    object : SportCatalogApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): SportCatalogResponse = SportCatalogResponse(SportCatalog.sports.map { it.toSchema() })
    }

/** Схема вида спорта для ответа. */
private fun CatalogSport.toSchema() =
    SportCatalogSportSchema(
        key = key,
        names = names.toSchema(),
        disciplines = disciplines.map { it.toSchema() },
    )

/** Схема дисциплины для ответа. */
private fun CatalogDiscipline.toSchema() =
    SportCatalogDisciplineSchema(
        key = key,
        names = names.toSchema(),
        aliases = aliases,
    )

/** Схема названий для ответа. */
private fun CatalogNames.toSchema() = SportCatalogNamesSchema(ru = ru, en = en)
