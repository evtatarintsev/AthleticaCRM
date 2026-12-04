package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.ClientImportApi
import org.athletica.crm.api.generated.models.ClientImportCommitRequest
import org.athletica.crm.api.generated.models.ClientImportCommitResponse
import org.athletica.crm.api.generated.models.ClientImportParseRequest
import org.athletica.crm.api.generated.models.ClientImportParseResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.leadSource.LeadSources
import org.athletica.crm.read.clients.import.importClientsParse
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.usecases.clients.import.importClientsCommit
import org.athletica.crm.usecases.finance.ClientPayments

/**
 * Реализация [ClientImportApi]: импорт клиентов из CSV. Загрузка самого файла идёт через `POST /upload`;
 * здесь — только разбор и применение маппинга к ранее загруженному файлу.
 */
context(db: Database, minio: MinioService)
fun clientImportApi(
    clients: Clients,
    balances: ClientPayments,
    leadSources: LeadSources,
    definitions: CustomFieldDefinitions,
): ClientImportApi =
    object : ClientImportApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun parse(call: RoutingCall, body: ClientImportParseRequest): ClientImportParseResponse = importClientsParse(body)

        context(ctx: EmployeeRequestContext)
        override suspend fun commit(call: RoutingCall, body: ClientImportCommitRequest): ClientImportCommitResponse = importClientsCommit(body, clients, balances, leadSources, definitions)
    }
