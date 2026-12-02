package org.athletica.crm.core.errors

/**
 * Базовое исключение ожидаемой ошибки приложения с машиночитаемым [code] и описанием [message].
 * Ошибка, не являющаяся [DomainError], означает сбой сервера: `StatusPages` отвечает HTTP 500,
 * а [code] и [message] пишутся только в лог.
 */
open class AppError(
    /** Машиночитаемый код ошибки. */
    open val code: String,
    /** Описание ошибки. */
    override val message: String,
) : RuntimeException(message)

/**
 * Бизнес-ошибка: клиент нарушил правило предметной области или прислал некорректные данные.
 * `StatusPages` отвечает HTTP 400, [code] и [message] уходят клиенту, поэтому сообщение локализуется
 * и не содержит технических деталей.
 */
open class DomainError(code: String, message: String) : AppError(code, message)

/** Универсальная реализация [DomainError] для случаев, не требующих отдельного типа. */
data class CommonDomainError(
    override val code: String,
    override val message: String,
) : DomainError(code, message) {
    override fun toString() = "$code: $message"
}
