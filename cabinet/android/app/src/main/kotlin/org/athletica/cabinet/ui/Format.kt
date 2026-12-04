package org.athletica.cabinet.ui

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.datetime.toJavaLocalDate
import org.athletica.cabinet.api.generated.Currency
import org.athletica.cabinet.api.generated.Money
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import kotlin.math.abs
import kotlin.time.Instant

/** Неразрывный пробел: разделитель разрядов и отступ перед символом валюты. */
private const val NBSP = ' '

/** Символ валюты [currency]. */
private fun symbol(currency: Currency): String =
    when (currency) {
        Currency.RUB -> "₽"
        Currency.USD -> "$"
        Currency.EUR -> "€"
        Currency.KZT -> "₸"
        Currency.BYN -> "Br"
        Currency.UAH -> "₴"
    }

/** Язык интерфейса по локали [locale]: английский или русский по умолчанию. */
fun isEnglish(locale: Locale): Boolean = locale.language == "en"

/**
 * Сумма [money] для показа на языке [locale] с символом валюты, как `ui/money.ts` веба:
 * «-1 200,50 ₽» по-русски и «-₽1,200.50» по-английски; [signed] — со знаком «+» у положительной.
 */
fun formatMoney(
    money: Money,
    locale: Locale,
    signed: Boolean = false,
): String {
    val en = isEnglish(locale)
    val minor = abs(money.minorUnits)
    val units =
        (minor / 100)
            .toString()
            .reversed()
            .chunked(3)
            .joinToString(if (en) "," else NBSP.toString())
            .reversed()
    val amount = "$units${if (en) "." else ","}${(minor % 100).toString().padStart(2, '0')}"
    val sign =
        if (money.minorUnits < 0) {
            "-"
        } else if (signed && money.minorUnits > 0) {
            "+"
        } else {
            ""
        }
    return if (en) "$sign${symbol(money.currency)}$amount" else "$sign$amount$NBSP${symbol(money.currency)}"
}

/** Форма слова для числа [n] по-русски: [one] — 1, 21; [few] — 2–4, 22–24; [many] — остальные. */
private fun ruPlural(
    n: Long,
    one: String,
    few: String,
    many: String,
): String =
    when {
        n % 10 == 1L && n % 100 != 11L -> one
        n % 10 in 2..4 && n % 100 !in 12..14 -> few
        else -> many
    }

/**
 * Сколько прошло от [instant] до [now] на языке [locale]: «сейчас», «2 минуты назад», «вчера»;
 * старше недели — дата в поясе [zone]. Порт `ui/ago.ts` веба.
 */
fun ago(
    instant: Instant,
    now: Instant,
    locale: Locale,
    zone: ZoneId = ZoneId.systemDefault(),
): String {
    val seconds = maxOf(0, (now - instant).inWholeSeconds)
    val en = isEnglish(locale)
    return when {
        seconds < 60 -> if (en) "now" else "сейчас"
        seconds < 3_600 -> unitAgo(seconds / 60, en, "minute", ruPlural(seconds / 60, "минуту", "минуты", "минут"))
        seconds < 86_400 -> unitAgo(seconds / 3_600, en, "hour", ruPlural(seconds / 3_600, "час", "часа", "часов"))
        seconds < 604_800 -> {
            val days = seconds / 86_400
            when {
                days == 1L -> if (en) "yesterday" else "вчера"
                days == 2L && !en -> "позавчера"
                else -> unitAgo(days, en, "day", ruPlural(days, "день", "дня", "дней"))
            }
        }
        else ->
            DateTimeFormatter
                .ofLocalizedDate(FormatStyle.MEDIUM)
                .withLocale(locale)
                .format(java.time.Instant.ofEpochSecond(instant.epochSeconds).atZone(zone))
    }
}

/** «[n] [ru] назад» или «[n] [en]s ago». */
private fun unitAgo(
    n: Long,
    en: Boolean,
    enUnit: String,
    ru: String,
): String = if (en) "$n $enUnit${if (n == 1L) "" else "s"} ago" else "$n $ru назад"

/** Время [time] без секунд: «10:00». */
fun hhmm(time: LocalTime): String = "${time.hour.toString().padStart(2, '0')}:${time.minute.toString().padStart(2, '0')}"

/** Дата [date] по шаблону [pattern] java.time на языке [locale]. */
fun formatDate(
    date: LocalDate,
    pattern: String,
    locale: Locale,
): String = DateTimeFormatter.ofPattern(pattern, locale).format(date.toJavaLocalDate())

/** «20 ноября» / «November 20». */
fun dayMonth(
    date: LocalDate,
    locale: Locale,
): String = formatDate(date, if (isEnglish(locale)) "MMMM d" else "d MMMM", locale)

/** «20 ноября 2026» / «November 20, 2026». */
fun fullDate(
    date: LocalDate,
    locale: Locale,
): String = formatDate(date, if (isEnglish(locale)) "MMMM d, yyyy" else "d MMMM yyyy", locale)
