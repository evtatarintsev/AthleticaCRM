package org.athletica.crm.usecases.clients.import

import kotlinx.datetime.LocalDate
import kotlinx.datetime.toKotlinLocalDate
import org.athletica.crm.api.generated.models.ClientImportCommitRequest
import org.athletica.crm.api.generated.models.ClientImportCommitResponse
import org.athletica.crm.api.generated.models.ClientImportCommitResponseCreatedLeadSource
import org.athletica.crm.api.generated.models.ClientImportCommitResponseRowResult
import org.athletica.crm.api.generated.models.ClientImportCommitResponseStatus
import org.athletica.crm.api.generated.models.ColumnMapping
import org.athletica.crm.api.generated.models.ImportTargetBalance
import org.athletica.crm.api.generated.models.ImportTargetBirthday
import org.athletica.crm.api.generated.models.ImportTargetCustomField
import org.athletica.crm.api.generated.models.ImportTargetGender
import org.athletica.crm.api.generated.models.ImportTargetLeadSource
import org.athletica.crm.api.generated.models.ImportTargetName
import org.athletica.crm.api.generated.models.ImportTargetSkip
import org.athletica.crm.api.generated.models.LeadSourceAction
import org.athletica.crm.api.generated.models.LeadSourceActionCreateNew
import org.athletica.crm.api.generated.models.LeadSourceActionSkip
import org.athletica.crm.api.generated.models.LeadSourceActionUseExisting
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Gender
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.customfields.CustomFieldValues
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.permissions.UserPermission.CAN_MANAGE_FINANCE
import org.athletica.crm.core.permissions.requireFinancePermission
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.customfields.CLIENT_CUSTOM_FIELD_ENTITY_TYPE
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.leadSource.LeadSource
import org.athletica.crm.domain.leadSource.LeadSourceDescription
import org.athletica.crm.domain.leadSource.LeadSources
import org.athletica.crm.read.clients.import.CsvReader
import org.athletica.crm.read.uploads.uploadById
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.storage.Transaction
import org.athletica.crm.usecases.finance.ClientPayments

private const val MAX_CSV_SIZE_BYTES = 10L * 1024 * 1024

/**
 * Валидирует и (при `dryRun = false`) импортирует клиентов из ранее загруженного CSV
 * согласно [ClientImportCommitRequest.columnMapping] и сопутствующим маппингам.
 *
 * Импорт идёт в одной транзакции. Строки с ошибками не блокируют импорт остальных —
 * каждая строка обрабатывается изолированно, ошибочные попадают в [ClientImportCommitResponseRowResult.errors].
 */
context(db: Database, minio: MinioService, ctx: EmployeeRequestContext)
suspend fun importClientsCommit(
    request: ClientImportCommitRequest,
    clients: Clients,
    balances: ClientPayments,
    leadSources: LeadSources,
    definitions: CustomFieldDefinitions,
): ClientImportCommitResponse {
    val upload =
        db.transaction { uploadById(request.uploadId) }
            ?: throw CommonDomainError("UPLOAD_NOT_FOUND", "Файл не найден")

    if (upload.sizeBytes > MAX_CSV_SIZE_BYTES) {
        throw CommonDomainError("FILE_TOO_BIG", "Файл превышает 10 МБ")
    }

    validateMapping(request.columnMapping)
    if (request.columnMapping.any { it.target is ImportTargetBalance }) {
        requireFinancePermission(CAN_MANAGE_FINANCE)
    }

    val bytes = minio.downloadObject(upload.objectKey)
    val parsed = CsvReader.parse(bytes)

    val columnIndex = parsed.headers.withIndex().associate { (i, h) -> h to i }
    val plan = buildPlan(request.columnMapping, columnIndex)

    return db.transaction {
        val existingLeadSources = leadSources.list().associateBy { it.name }
        val customDefs =
            definitions
                .all(CLIENT_CUSTOM_FIELD_ENTITY_TYPE)
                .associateBy { it.fieldKey.value }

        val createdLeadSources =
            if (request.dryRun) {
                emptyList()
            } else {
                createMissingLeadSources(
                    leadSourceMapping = request.leadSourceMapping,
                    existingByName = existingLeadSources,
                    leadSources = leadSources,
                )
            }

        val leadSourceIdByCsvValue: Map<String, LeadSourceId> =
            resolveLeadSourceIds(
                leadSourceMapping = request.leadSourceMapping,
                existingByName = existingLeadSources,
                created = createdLeadSources,
            )

        val balanceNote = "Импорт CSV ${upload.originalName} от ${today()}"
        val rows =
            parsed.rows.mapIndexed { idx, row ->
                processRow(
                    rowNumber = idx + 1,
                    row = row,
                    plan = plan,
                    request = request,
                    customDefs = customDefs,
                    leadSourceIdByCsvValue = leadSourceIdByCsvValue,
                    clients = clients,
                    balances = balances,
                    balanceNote = balanceNote,
                )
            }

        ClientImportCommitResponse(
            totalRows = parsed.rows.size,
            imported = rows.count { it.status == ClientImportCommitResponseStatus.OK },
            skipped = rows.count { it.status == ClientImportCommitResponseStatus.ERROR },
            rows = rows,
            createdLeadSources = createdLeadSources.map { ClientImportCommitResponseCreatedLeadSource(it.id, it.name) },
        )
    }
}

/**
 * Готовый к исполнению план импорта: индексы CSV-колонок для каждого назначения.
 * Custom-поля собраны в карту `csvIndex → fieldKey`.
 */
private data class ImportPlan(
    val nameIndex: Int,
    val birthdayIndex: Int?,
    val genderIndex: Int?,
    val leadSourceIndex: Int?,
    val balanceIndex: Int?,
    val customFieldIndices: Map<Int, String>,
)

private fun validateMapping(mapping: List<ColumnMapping>) {
    val builtInCounts =
        mapping
            .groupingBy { it.target::class.qualifiedName ?: "?" }
            .eachCount()
    if (mapping.none { it.target is ImportTargetName }) {
        throw CommonDomainError("MAPPING_NAME_MISSING", "Не выбрана колонка с ФИО")
    }
    listOf(
        ImportTargetName::class.qualifiedName!! to "MAPPING_NAME_DUPLICATED",
        ImportTargetBirthday::class.qualifiedName!! to "MAPPING_BIRTHDAY_DUPLICATED",
        ImportTargetGender::class.qualifiedName!! to "MAPPING_GENDER_DUPLICATED",
        ImportTargetLeadSource::class.qualifiedName!! to "MAPPING_LEAD_SOURCE_DUPLICATED",
        ImportTargetBalance::class.qualifiedName!! to "MAPPING_BALANCE_DUPLICATED",
    ).forEach { (className, code) ->
        if ((builtInCounts[className] ?: 0) > 1) {
            throw CommonDomainError(code, "В маппинге несколько колонок ссылаются на одно поле")
        }
    }
}

private fun buildPlan(
    mapping: List<ColumnMapping>,
    columnIndex: Map<String, Int>,
): ImportPlan {
    fun indexOf(column: String): Int =
        columnIndex[column]
            ?: throw CommonDomainError("MAPPING_UNKNOWN_COLUMN", "Колонка не найдена в CSV: $column")

    var nameIdx: Int? = null
    var birthdayIdx: Int? = null
    var genderIdx: Int? = null
    var leadSourceIdx: Int? = null
    var balanceIdx: Int? = null
    val customs = mutableMapOf<Int, String>()
    mapping.forEach { cm ->
        when (val target = cm.target) {
            ImportTargetSkip -> {}
            ImportTargetName -> nameIdx = indexOf(cm.sourceColumn)
            ImportTargetBirthday -> birthdayIdx = indexOf(cm.sourceColumn)
            ImportTargetGender -> genderIdx = indexOf(cm.sourceColumn)
            ImportTargetLeadSource -> leadSourceIdx = indexOf(cm.sourceColumn)
            ImportTargetBalance -> balanceIdx = indexOf(cm.sourceColumn)
            is ImportTargetCustomField -> customs[indexOf(cm.sourceColumn)] = target.key.value
        }
    }

    return ImportPlan(
        nameIndex = nameIdx ?: throw CommonDomainError("MAPPING_NAME_MISSING", "Не выбрана колонка с ФИО"),
        birthdayIndex = birthdayIdx,
        genderIndex = genderIdx,
        leadSourceIndex = leadSourceIdx,
        balanceIndex = balanceIdx,
        customFieldIndices = customs,
    )
}

context(ctx: EmployeeRequestContext, tr: Transaction)
private suspend fun createMissingLeadSources(
    leadSourceMapping: Map<String, LeadSourceAction>,
    existingByName: Map<String, LeadSource>,
    leadSources: LeadSources,
): List<LeadSource> {
    val toCreate =
        leadSourceMapping.values
            .filterIsInstance<LeadSourceActionCreateNew>()
            .map { it.name }
            .filter { it.value !in existingByName }
            .distinct()
    return toCreate.map { name ->
        val created = leadSources.new(id = LeadSourceId.new(), name = name, description = LeadSourceDescription.EMPTY)
        created.save()
        created
    }
}

private fun resolveLeadSourceIds(
    leadSourceMapping: Map<String, LeadSourceAction>,
    existingByName: Map<String, LeadSource>,
    created: List<LeadSource>,
): Map<String, LeadSourceId> {
    val byName = existingByName + created.associateBy { it.name }
    return leadSourceMapping.mapNotNull { (csvValue, action) ->
        when (action) {
            is LeadSourceActionUseExisting -> csvValue to action.id
            is LeadSourceActionCreateNew -> byName[action.name.value]?.let { csvValue to it.id }
            LeadSourceActionSkip -> null
        }
    }.toMap()
}

context(ctx: EmployeeRequestContext, tr: Transaction)
private suspend fun processRow(
    rowNumber: Int,
    row: List<String?>,
    plan: ImportPlan,
    request: ClientImportCommitRequest,
    customDefs: Map<String, CustomFieldDefinition>,
    leadSourceIdByCsvValue: Map<String, LeadSourceId>,
    clients: Clients,
    balances: ClientPayments,
    balanceNote: String,
): ClientImportCommitResponseRowResult {
    val errors = mutableListOf<String>()

    val name =
        ValueParsers.parseName(row.getOrNull(plan.nameIndex))
            .fold(
                ifInvalid = {
                    errors += "Пустое имя"
                    null
                },
                ifOk = { it },
            )

    val birthday: LocalDate? =
        plan.birthdayIndex?.let { idx ->
            ValueParsers.parseDate(row.getOrNull(idx), request.dateFormat)
                .fold(
                    ifInvalid = {
                        errors += "Не удалось распознать дату: ${row.getOrNull(idx)}"
                        null
                    },
                    ifOk = { it },
                )
        }

    val gender: Gender =
        plan.genderIndex
            ?.let { idx ->
                ValueParsers.parseGender(row.getOrNull(idx), request.genderMapping)
                    .fold(
                        ifInvalid = {
                            errors += "Неизвестное значение пола: ${row.getOrNull(idx)}"
                            null
                        },
                        ifOk = { it },
                    )
            } ?: request.defaultGender

    val leadSourceId: LeadSourceId? =
        plan.leadSourceIndex?.let { idx ->
            val raw = row.getOrNull(idx)?.trim().orEmpty()
            if (raw.isEmpty()) null else leadSourceIdByCsvValue[raw]
        }

    val balance: Money? =
        plan.balanceIndex?.let { idx ->
            ValueParsers.parseMoney(row.getOrNull(idx), ctx.currency)
                .fold(
                    ifInvalid = {
                        errors += "Не удалось распознать баланс: ${row.getOrNull(idx)}"
                        null
                    },
                    ifOk = { it },
                )
        }

    val customFields = collectCustomFields(row, plan, customDefs, errors)

    if (errors.isNotEmpty() || name == null) {
        return ClientImportCommitResponseRowResult(rowNumber = rowNumber, status = ClientImportCommitResponseStatus.ERROR, errors = errors)
    }

    if (request.dryRun) {
        return ClientImportCommitResponseRowResult(rowNumber = rowNumber, status = ClientImportCommitResponseStatus.OK)
    }

    return try {
        val client =
            clients.new(
                id = ClientId.new(),
                name = name,
                avatarId = null,
                birthday = birthday,
                gender = gender,
                leadSourceId = leadSourceId,
                customFields = customFields,
            )
        if (balance != null && !balance.isZero) {
            balances.adjust(client, balance, balanceNote)
        }
        ClientImportCommitResponseRowResult(rowNumber = rowNumber, status = ClientImportCommitResponseStatus.OK)
    } catch (err: DomainError) {
        ClientImportCommitResponseRowResult(
            rowNumber = rowNumber,
            status = ClientImportCommitResponseStatus.ERROR,
            errors = listOf(err.message),
        )
    }
}

private fun collectCustomFields(
    row: List<String?>,
    plan: ImportPlan,
    defs: Map<String, CustomFieldDefinition>,
    errors: MutableList<String>,
): List<CustomFieldValue> {
    val values =
        plan.customFieldIndices.mapNotNull { (idx, key) ->
            val raw = row.getOrNull(idx)?.trim()?.takeIf { it.isNotEmpty() } ?: return@mapNotNull null
            val def =
                defs[key] ?: run {
                    errors += "Неизвестное кастомное поле: $key"
                    return@mapNotNull null
                }
            buildCustomFieldValue(def, raw, errors)
        }
    return try {
        CustomFieldValues(defs.values.toList()).forCreation(values)
    } catch (err: DomainError) {
        errors += "${err.code}: ${err.message}"
        emptyList()
    }
}

private fun buildCustomFieldValue(
    def: CustomFieldDefinition,
    raw: String,
    errors: MutableList<String>,
): CustomFieldValue? =
    when (def) {
        is CustomFieldDefinition.Text,
        is CustomFieldDefinition.Phone,
        is CustomFieldDefinition.Email,
        is CustomFieldDefinition.Url,
        -> CustomFieldValue.Text(def.fieldKey, raw)

        is CustomFieldDefinition.Number ->
            ValueParsers.parseDecimal(raw).fold(
                ifInvalid = {
                    errors += "Не удалось распознать число для поля ${def.fieldKey.value}"
                    null
                },
                ifOk = { num -> num?.let { CustomFieldValue.Number(def.fieldKey, it) } },
            )

        is CustomFieldDefinition.Date ->
            ValueParsers.parseDate(raw, customPattern = null).fold(
                ifInvalid = {
                    errors += "Не удалось распознать дату для поля ${def.fieldKey.value}"
                    null
                },
                ifOk = { date -> date?.let { CustomFieldValue.Date(def.fieldKey, it) } },
            )

        is CustomFieldDefinition.Bool -> CustomFieldValue.Bool(def.fieldKey, parseBool(raw))

        is CustomFieldDefinition.Select ->
            CustomFieldValue.Select(def.fieldKey, def.options.firstOrNull { it.equals(raw, ignoreCase = true) } ?: raw)
    }

private fun parseBool(raw: String): Boolean =
    when (raw.trim().lowercase()) {
        "1", "true", "да", "yes", "y", "+" -> true
        else -> false
    }

private fun today(): LocalDate = java.time.LocalDate.now(java.time.ZoneOffset.UTC).toKotlinLocalDate()
