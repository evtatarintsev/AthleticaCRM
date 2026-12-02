package org.athletica.crm.api

import org.athletica.crm.api.generated.models.ClientListItem
import org.athletica.crm.api.generated.models.ExportFormat
import org.athletica.crm.api.generated.models.ReportValue
import org.athletica.crm.api.generated.models.ReportValueAmount
import org.athletica.crm.api.generated.models.ReportValueCount
import org.athletica.crm.api.generated.models.ReportValuePercent
import org.athletica.crm.api.generated.models.SessionColorKey
import org.athletica.crm.core.customfields.CustomFieldValue
import kotlin.math.abs

/** Пределы размера пакетной карточки импорта в ответе ассистента. */
object AssistantImportLimits {
    /** Сколько проблемных строк попадает в карточку. */
    const val PROBLEM_ROWS = 200

    /** Сколько готовых строк показывается в превью. */
    const val PREVIEW_ROWS = 20
}

/** Пределы ответа разбора файла импорта клиентов. */
object ClientImportParseLimits {
    /** Сколько уникальных значений колонки попадает в ответ. */
    const val UNIQUE_VALUES_LIMIT = 200

    /** Сколько первых строк файла попадает в предпросмотр. */
    const val SAMPLE_ROWS_LIMIT = 10
}

/** Расширение имени файла и значение параметра запроса `format`. */
val ExportFormat.extension: String
    get() =
        when (this) {
            ExportFormat.CSV -> "csv"
            ExportFormat.XLSX -> "xlsx"
        }

/** Формат выгрузки по значению параметра запроса [value]; неизвестное или пустое значение — CSV. */
fun exportFormat(value: String?): ExportFormat = ExportFormat.entries.firstOrNull { it.extension == value?.lowercase() } ?: ExportFormat.CSV

/** Ключи, из которых сервер выбирает цвет карточки занятия, в фиксированном порядке; `UNKNOWN` — только для клиентов. */
val sessionColorPalette: List<SessionColorKey> = SessionColorKey.entries - SessionColorKey.UNKNOWN

/** Значение кастомного поля клиента по ключу [fieldKey], либо `null`, если поле не заполнено. */
fun ClientListItem.field(fieldKey: String): CustomFieldValue? = customFields.firstOrNull { it.fieldKey.value == fieldKey }

/**
 * Изменение показателя [value] к прошлому значению [base] — общее правило для веба и файла:
 * для сумм и количеств — относительное к модулю прошлого значения (`0.1` — рост на 10%; при
 * отрицательном прошлом значении рост остаётся положительным), для долей — разница в долях
 * (`0.04` — на 4 процентных пункта). `null` — сравнивать не с чем (нет прошлого значения,
 * оно нулевое или другого вида).
 */
fun reportChange(
    value: ReportValue,
    base: ReportValue?,
): Double? =
    when {
        value is ReportValueAmount && base is ReportValueAmount && base.amount.minorUnits != 0L ->
            (value.amount.minorUnits - base.amount.minorUnits).toDouble() / abs(base.amount.minorUnits)
        value is ReportValueCount && base is ReportValueCount && base.count != 0L -> (value.count - base.count).toDouble() / abs(base.count)
        value is ReportValuePercent && base is ReportValuePercent -> value.share - base.share
        else -> null
    }
