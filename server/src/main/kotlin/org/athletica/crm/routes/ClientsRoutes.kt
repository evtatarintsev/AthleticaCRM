package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.ClientField
import org.athletica.crm.api.exportFormat
import org.athletica.crm.api.field
import org.athletica.crm.api.generated.ClientsApi
import org.athletica.crm.api.generated.models.AddClientToGroupsRequest
import org.athletica.crm.api.generated.models.AddClientsToGroupRequest
import org.athletica.crm.api.generated.models.ArchiveClientRequest
import org.athletica.crm.api.generated.models.AttachClientDocRequest
import org.athletica.crm.api.generated.models.ClientContactInput
import org.athletica.crm.api.generated.models.ClientContactSchema
import org.athletica.crm.api.generated.models.ClientDetailResponse
import org.athletica.crm.api.generated.models.ClientDoc
import org.athletica.crm.api.generated.models.ClientExportRequest
import org.athletica.crm.api.generated.models.ClientGroup
import org.athletica.crm.api.generated.models.ClientListItem
import org.athletica.crm.api.generated.models.ClientListRequest
import org.athletica.crm.api.generated.models.ClientListResponse
import org.athletica.crm.api.generated.models.ClientSort
import org.athletica.crm.api.generated.models.ClientSortField
import org.athletica.crm.api.generated.models.ClientState
import org.athletica.crm.api.generated.models.ClientUnpaidSessionsRequest
import org.athletica.crm.api.generated.models.ConfirmMedicalCertificateRequest
import org.athletica.crm.api.generated.models.CreateClientRequest
import org.athletica.crm.api.generated.models.DeleteClientDocRequest
import org.athletica.crm.api.generated.models.EditClientRequest
import org.athletica.crm.api.generated.models.MedicalCertificateClientRequest
import org.athletica.crm.api.generated.models.MedicalCertificateSchema
import org.athletica.crm.api.generated.models.RemoveClientFromGroupRequest
import org.athletica.crm.api.generated.models.RenameClientDocRequest
import org.athletica.crm.api.generated.models.RestoreClientRequest
import org.athletica.crm.api.generated.models.SetMedicalCertificateRequest
import org.athletica.crm.api.generated.models.SortDirectionSchema
import org.athletica.crm.api.generated.models.UnpaidSessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Gender
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.core.customfields.displayValue
import org.athletica.crm.core.entityids.ClientContactId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.core.permissions.requireFinancePermission
import org.athletica.crm.domain.clientcontacts.ClientContact
import org.athletica.crm.domain.clientcontacts.ClientContacts
import org.athletica.crm.domain.clients.ActiveClient
import org.athletica.crm.domain.clients.ArchivedClient
import org.athletica.crm.domain.clients.Client
import org.athletica.crm.domain.clients.ClientDocName
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.clients.activeById
import org.athletica.crm.domain.clients.archive
import org.athletica.crm.domain.clients.clientDoc
import org.athletica.crm.domain.clients.restore
import org.athletica.crm.domain.customfields.CLIENT_CUSTOM_FIELD_ENTITY_TYPE
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.enrollments.Enrollments
import org.athletica.crm.domain.enrollments.addToGroups
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.clients.ClientListQuery
import org.athletica.crm.read.clients.ClientSortColumn
import org.athletica.crm.read.clients.ClientSortCriterion
import org.athletica.crm.routes.export.ExportCell
import org.athletica.crm.routes.export.ExportTable
import org.athletica.crm.routes.export.exportFile
import org.athletica.crm.routes.export.textCell
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.storage.Transaction
import org.athletica.crm.usecases.medicalcertificates.MedicalCertificateActions
import kotlin.time.Clock
import kotlin.time.Instant

/** Реализация [ClientsApi]: клиенты — список и выгрузка, карточка, группы, документы, медсправка, архив. */
context(db: Database, clock: Clock)
fun clientsApi(
    clients: Clients,
    views: ReadViews,
    enrollments: Enrollments,
    definitions: CustomFieldDefinitions,
    contacts: ClientContacts,
    calendar: OrgCalendar,
    certificates: MedicalCertificateActions,
    minio: MinioService,
): ClientsApi =
    object : ClientsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun unpaidSessions(call: RoutingCall, body: ClientUnpaidSessionsRequest): UnpaidSessionsResponse = db.transaction { views.unpaidSessions.byClient(body.clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: ClientListRequest): ClientListResponse = db.transaction { views.clientList.page(body.toQuery(calendar.today())) }

        context(ctx: EmployeeRequestContext)
        override suspend fun export(call: RoutingCall, body: ClientExportRequest): ByteArray {
            if (ClientField.BALANCE.apiKey in body.fields) {
                requireFinancePermission(UserPermission.CAN_VIEW_CLIENT_BALANCE)
            }
            val (items, customDefs) =
                db.transaction {
                    val items = views.clientList.page(ClientListQuery(today = calendar.today(), withMemberships = false, limit = null)).clients
                    Pair(items, definitions.all(CLIENT_CUSTOM_FIELD_ENTITY_TYPE))
                }
            return call.exportFile("clients", exportFormat(call.request.queryParameters["format"]), clientsTable(items, body.fields, customDefs))
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, id: ClientId): ClientDetailResponse =
            db.transaction {
                val client = clients.byId(id)
                client.detailResponse(views.clientBalance.byClient(client.id), contacts.byClient(client.id), views.certificateOf(client.id, minio, clock.now()))
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateClientRequest): ClientDetailResponse =
            db.transaction {
                val client =
                    clients
                        .new(
                            body.id,
                            body.name,
                            body.avatarId,
                            body.birthday,
                            body.gender,
                            body.leadSourceId,
                            body.customFields,
                        )
                contacts.replace(client, body.contacts.toDomain(client.id))
                val balance = views.clientBalance.byClient(client.id)
                client.detailResponse(balance, contacts.byClient(client.id), views.certificateOf(client.id, minio, clock.now()))
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun edit(call: RoutingCall, body: EditClientRequest): ClientDetailResponse =
            db.transaction {
                val client =
                    clients
                        .activeById(body.id)
                        .withNew(
                            body.name,
                            body.avatarId,
                            body.birthday,
                            body.gender,
                            body.leadSourceId,
                            body.customFields,
                        ).apply { save() }
                contacts.replace(client, body.contacts.toDomain(client.id))
                val balance = views.clientBalance.byClient(client.id)
                client.detailResponse(balance, contacts.byClient(client.id), views.certificateOf(client.id, minio, clock.now()))
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun addToGroup(call: RoutingCall, body: AddClientsToGroupRequest) {
            db.transaction { enrollments.add(body.groupId, body.clientIds) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun addToGroups(call: RoutingCall, body: AddClientToGroupsRequest) {
            db.transaction { enrollments.addToGroups(body.clientId, body.groupIds) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun removeFromGroup(call: RoutingCall, body: RemoveClientFromGroupRequest) {
            db.transaction { enrollments.remove(body.groupId, body.clientIds) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun docsAttach(call: RoutingCall, body: AttachClientDocRequest) {
            db.transaction {
                clients
                    .activeById(body.clientId)
                    .attachDoc(clientDoc(body.uploadId, ClientDocName.from(body.name), clock.now(), body.docId))
                    .save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun docsRename(call: RoutingCall, body: RenameClientDocRequest) {
            db.transaction {
                clients
                    .activeById(body.clientId)
                    .renameDoc(body.docId, ClientDocName.from(body.name))
                    .save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun docsDelete(call: RoutingCall, body: DeleteClientDocRequest) {
            db.transaction {
                clients
                    .activeById(body.clientId)
                    .deleteDoc(body.docId)
                    .save()
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificateSet(call: RoutingCall, body: SetMedicalCertificateRequest) {
            certificates.set(body.clientId, body.validUntil, body.uploadId)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificateClear(call: RoutingCall, body: MedicalCertificateClientRequest) {
            certificates.clear(body.clientId)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificateConfirm(call: RoutingCall, body: ConfirmMedicalCertificateRequest) {
            certificates.confirm(body.clientId, body.validUntil)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun medicalCertificateReject(call: RoutingCall, body: MedicalCertificateClientRequest) {
            certificates.reject(body.clientId)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun archive(call: RoutingCall, body: ArchiveClientRequest) {
            db.transaction { body.clientIds.forEach { id -> clients.archive(id) } }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun restore(call: RoutingCall, body: RestoreClientRequest) {
            db.transaction { body.clientIds.forEach { id -> clients.restore(id) } }
        }
    }

/** Справка клиента [id] на момент [now] для ответа карточки со ссылками от [minio]; `null` — настройка выключена. */
context(ctx: EmployeeRequestContext, tr: Transaction)
private suspend fun ReadViews.certificateOf(id: ClientId, minio: MinioService, now: Instant) = clientMedicalCertificate.byClient(id, now)?.toSchema(minio)

/** Ответ карточки клиента с балансом [balance], контактами [contacts] и справкой [medicalCertificate]. */
fun Client.detailResponse(balance: Money, contacts: List<ClientContact>, medicalCertificate: MedicalCertificateSchema? = null) =
    ClientDetailResponse(
        id = id,
        name = name,
        createdAt = createdAt,
        avatarId = avatarId,
        birthday = birthday,
        gender = gender,
        groups = groups.map { ClientGroup(it.id, it.name) },
        balance = balance,
        docs = docs.map { ClientDoc(it.id, it.uploadId, it.name.value, it.createdAt) },
        leadSourceId = leadSourceId,
        customFields = customFields,
        contacts = contacts.map { it.toSchema() },
        state = state,
        medicalCertificate = medicalCertificate,
    )

/** Состояние клиента в терминах API-схемы (выводится из типа доменной сущности). */
val Client.state: ClientState
    get() =
        when (this) {
            is ActiveClient -> ClientState.ACTIVE
            is ArchivedClient -> ClientState.ARCHIVED
        }

/** Маппинг доменного контакта клиента в схему ответа. */
private fun ClientContact.toSchema(): ClientContactSchema =
    ClientContactSchema(
        id = id,
        type = type,
        value = value,
        label = label,
        isPrimary = isPrimary,
    )

/** Маппинг контактов из запроса в доменные сущности клиента [clientId] с новыми идентификаторами. */
private fun List<ClientContactInput>.toDomain(clientId: ClientId): List<ClientContact> = map { ClientContact(ClientContactId.new(), clientId, it.type, it.value, it.label, it.isPrimary) }

/** Максимальный размер страницы списка клиентов: защищает от чрезмерных запросов. */
private const val MAX_CLIENT_PAGE_SIZE = 100

/**
 * Преобразует запрос списка из API в параметры выборки: нормализует пагинацию и сортировку
 * (непустой `sort` заменяет одиночные `sortField`/`sortDirection`). Поднимает `INVALID_CLIENT_SORT`,
 * если поле сортировки повторяется или `NEXT_BIRTHDAY` задан без фильтра по дню рождения.
 * [today] — «сегодня» организации, на которое проекция выводит признаки абонементов.
 */
context(ctx: RequestContext)
internal fun ClientListRequest.toQuery(today: LocalDate): ClientListQuery {
    val criteria = sort?.takeIf { it.isNotEmpty() } ?: listOf(ClientSort(sortField, sortDirection))
    if (criteria.map { it.field }.distinct().size != criteria.size ||
        (birthday == null && criteria.any { it.field == ClientSortField.NEXT_BIRTHDAY })
    ) {
        throw CommonDomainError("INVALID_CLIENT_SORT", Messages.InvalidClientSort.localize())
    }
    return ClientListQuery(
        today = today,
        archived = archived,
        search = name?.takeIf { it.isNotBlank() },
        gender = gender,
        hasDebt = hasDebt,
        noGroup = noGroup,
        groupId = groupId,
        birthday = birthday,
        medicalCertificate = medicalCertificate,
        sort =
            criteria.map { criterion ->
                ClientSortCriterion(
                    column =
                        when (criterion.field) {
                            ClientSortField.NAME -> ClientSortColumn.NAME
                            ClientSortField.BALANCE -> ClientSortColumn.BALANCE
                            ClientSortField.BIRTHDAY -> ClientSortColumn.BIRTHDAY
                            ClientSortField.NEXT_BIRTHDAY -> ClientSortColumn.NEXT_BIRTHDAY
                            ClientSortField.MEDICAL_CERTIFICATE -> ClientSortColumn.MEDICAL_CERTIFICATE
                        },
                    ascending = criterion.direction == SortDirectionSchema.Asc,
                )
            },
        limit = limit.coerceIn(1, MAX_CLIENT_PAGE_SIZE),
        offset = offset.coerceAtLeast(0),
    )
}

/**
 * Таблица выгрузки списка клиентов [clients].
 * Колонка «Имя» всегда первая. Остальные колонки соответствуют [fields] в порядке передачи.
 * Неизвестные ключи (не из [ClientField] и не из [customDefs]) молча пропускаются.
 */
private fun clientsTable(
    clients: List<ClientListItem>,
    fields: List<String>,
    customDefs: List<CustomFieldDefinition>,
): ExportTable {
    val customByKey = customDefs.associateBy { it.fieldKey.value }
    val resolved =
        fields.mapNotNull { key ->
            ClientField.byKey(key)?.let { ResolvedField.Standard(it) }
                ?: customByKey[key]?.let { ResolvedField.Custom(it) }
        }
    return ExportTable(
        headers = listOf("Имя") + resolved.map { it.header() },
        rows = clients.map { client -> listOf(ExportCell.Text(client.name)) + resolved.map { it.value(client) } },
    )
}

/** Колонка экспорта, разрешённая в стандартное или кастомное поле. */
private sealed class ResolvedField {
    abstract fun header(): String

    abstract fun value(client: ClientListItem): ExportCell

    data class Standard(val field: ClientField) : ResolvedField() {
        override fun header(): String =
            when (field) {
                ClientField.BIRTHDAY -> "Дата рождения"
                ClientField.GENDER -> "Пол"
                ClientField.GROUPS -> "Группы"
                ClientField.BALANCE -> "Баланс"
            }

        override fun value(client: ClientListItem): ExportCell =
            when (field) {
                ClientField.BIRTHDAY -> client.birthday?.let(ExportCell::Day) ?: ExportCell.Empty
                ClientField.GENDER ->
                    when (client.gender) {
                        Gender.MALE -> ExportCell.Text("М")
                        Gender.FEMALE -> ExportCell.Text("Ж")
                    }

                ClientField.GROUPS -> textCell(client.groups.joinToString("; ") { it.name })
                ClientField.BALANCE -> ExportCell.Amount(client.balance)
            }
    }

    data class Custom(val definition: CustomFieldDefinition) : ResolvedField() {
        override fun header(): String = definition.label

        override fun value(client: ClientListItem): ExportCell = textCell(client.field(definition.fieldKey.value)?.displayValue())
    }
}
