package org.athletica.crm.usecases.clients.import

import kotlinx.datetime.LocalDate
import kotlinx.datetime.toKotlinLocalDate
import org.athletica.crm.core.Gender
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.time.format.ResolverStyle

/**
 * Чистые парсеры значений из CSV.
 * Стратегия: не угадывать локали — все неоднозначные значения должны быть явно сопоставлены
 * пользователем на шаге маппинга. Пустая строка/null во всех парсерах превращается в `null`.
 */
object ValueParsers {
    private val MONEY_REGEX = Regex("([+-]?)(\\d*)(?:\\.(\\d*))?")

    /**
     * Распространённые форматы дат, которые проверяются по умолчанию (если пользователь не задал свой).
     * Порядок имеет значение — первый подошедший выигрывает.
     */
    val DEFAULT_DATE_FORMATS: List<String> =
        listOf(
            "dd.MM.yyyy",
            "yyyy-MM-dd",
            "dd/MM/yyyy",
            "dd-MM-yyyy",
            "d.M.yyyy",
        )

    /**
     * Парсит значение пола по пользовательскому маппингу.
     * [raw] — значение из ячейки CSV (как есть, без trim).
     * [mapping] — таблица «значение из CSV → [Gender]», собранная в UI на шаге маппинга.
     *
     * Семантика:
     * - пусто/null → `null` (клиенту проставится defaultGender уровнем выше);
     * - значение есть в [mapping] → возвращается соответствующий [Gender];
     * - значение не пустое и не покрыто [mapping] → ошибка `UNMAPPED_GENDER_VALUE`.
     */
    fun parseGender(raw: String?, mapping: Map<String, Gender>): Parsed<Gender?> {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) {
            return Parsed.Ok(null)
        }
        return mapping[trimmed]?.let { Parsed.Ok(it) }
            ?: Parsed.Invalid("UNMAPPED_GENDER_VALUE: $trimmed")
    }

    /**
     * Парсит дату из CSV.
     * Если [customPattern] задан — пробует только его (строгий разбор).
     * Иначе перебирает [DEFAULT_DATE_FORMATS]. Пустая строка → `null`.
     */
    fun parseDate(raw: String?, customPattern: String?): Parsed<LocalDate?> {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) {
            return Parsed.Ok(null)
        }
        val patterns = customPattern?.let { listOf(it) } ?: DEFAULT_DATE_FORMATS
        patterns.forEach { pattern ->
            val parsed = tryParseDate(trimmed, pattern)
            if (parsed != null) {
                return Parsed.Ok(parsed)
            }
        }
        return Parsed.Invalid("INVALID_DATE: $trimmed")
    }

    /**
     * Парсит числовое значение (баланс, скидку и т.п.) из CSV.
     * Поддерживает запятую и точку как десятичный разделитель, удаляет обычные и неразрывные пробелы.
     * Пустая строка → `null`.
     */
    fun parseDecimal(raw: String?): Parsed<Double?> {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) {
            return Parsed.Ok(null)
        }
        val normalized =
            trimmed
                .replace(" ", "")
                .replace(" ", "")
                .replace(',', '.')
        return normalized.toDoubleOrNull()?.let { Parsed.Ok(it) }
            ?: Parsed.Invalid("INVALID_DECIMAL: $trimmed")
    }

    /**
     * Парсит денежную сумму (баланс) из CSV в [Money] валюты [currency] без промежуточного `Double`.
     * Поддерживает знак, запятую и точку как десятичный разделитель, обычные и неразрывные пробелы
     * между разрядами. Больше дробных знаков, чем [Currency.fractionDigits], — ошибка.
     * Пустая строка → `null`.
     */
    fun parseMoney(raw: String?, currency: Currency): Parsed<Money?> {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) {
            return Parsed.Ok(null)
        }
        val normalized =
            trimmed
                .replace(" ", "")
                .replace("\u00A0", "")
                .replace(',', '.')
        val match = MONEY_REGEX.matchEntire(normalized) ?: return Parsed.Invalid("INVALID_DECIMAL: $trimmed")
        val (sign, whole, fraction) = match.destructured
        if (whole.isEmpty() && fraction.isEmpty()) {
            return Parsed.Invalid("INVALID_DECIMAL: $trimmed")
        }
        if (fraction.length > currency.fractionDigits) {
            return Parsed.Invalid("TOO_MANY_FRACTION_DIGITS: $trimmed")
        }
        val minor =
            (whole + fraction.padEnd(currency.fractionDigits, '0')).ifEmpty { "0" }.toLongOrNull()
                ?: return Parsed.Invalid("INVALID_DECIMAL: $trimmed")
        return Parsed.Ok(Money(if (sign == "-") -minor else minor, currency))
    }

    /**
     * Парсит ФИО клиента: trim и проверка непустоты.
     * Никакой постобработки — хвосты вида «(чт,сб)» остаются в имени.
     */
    fun parseName(raw: String?): Parsed<NonBlankName> =
        try {
            Parsed.Ok(NonBlankName.from(raw.orEmpty()))
        } catch (e: DomainError) {
            Parsed.Invalid("EMPTY_NAME")
        }

    /**
     * Разбирает [value] по шаблону [pattern] строго: несуществующий день («31.02») — `null`, а не последний день
     * месяца. Строгий режим требует год `u` вместо `y` (год эры), поэтому шаблон переводится на `u`.
     */
    private fun tryParseDate(value: String, pattern: String): LocalDate? =
        try {
            java.time.LocalDate
                .parse(value, DateTimeFormatter.ofPattern(pattern.replace('y', 'u')).withResolverStyle(ResolverStyle.STRICT))
                .toKotlinLocalDate()
        } catch (e: DateTimeParseException) {
            null
        } catch (e: IllegalArgumentException) {
            null
        }
}

/** Результат разбора значения ячейки CSV: значение или причина ошибки. */
sealed interface Parsed<out T> {
    /** Значение разобрано: [value]. */
    data class Ok<out T>(val value: T) : Parsed<T>

    /** Значение не разобрано; [reason] — код ошибки с исходным значением. */
    data class Invalid(val reason: String) : Parsed<Nothing>

    /** Результат [ifInvalid] для ошибки или [ifOk] для значения. */
    fun <R> fold(ifInvalid: (String) -> R, ifOk: (T) -> R): R =
        when (this) {
            is Ok -> ifOk(value)
            is Invalid -> ifInvalid(reason)
        }

    /** Значение или `null` при ошибке. */
    fun getOrNull(): T? = fold({ null }, { it })
}
