package org.athletica.crm.storage

import io.r2dbc.postgresql.api.PostgresqlException
import io.r2dbc.spi.R2dbcDataIntegrityViolationException
import io.r2dbc.spi.R2dbcException
import org.athletica.crm.core.errors.AppError

/**
 * Ошибка БД, которую бросает [QueryBuilder]. Это не [org.athletica.crm.core.errors.DomainError]:
 * если репозиторий не перевёл её в доменную ошибку, маршрут ответит HTTP 500.
 */
sealed class DbError(code: String, message: String) : AppError(code, message)

/**
 * Нарушение ограничения целостности (уникальность, внешний ключ, CHECK, NOT NULL).
 * [constraint] — имя нарушенного ограничения; `null`, если PostgreSQL его не сообщил (например, NOT NULL).
 * [message] — текст ошибки драйвера, только для лога.
 */
data class ConstraintViolation(
    val constraint: String?,
    override val message: String,
) : DbError("CONSTRAINT_VIOLATION", message)

/**
 * Значение запроса, которое PostgreSQL отверг как данные (SQLSTATE класса 22): слишком длинная строка,
 * переполнение числа, неразбираемая дата или JSON, символ NUL. Значение пришло от клиента, поэтому HTTP 400.
 * [message] — текст ошибки драйвера, только для лога.
 */
data class InvalidValue(
    override val message: String,
) : DbError("INVALID_VALUE", message)

/** Отвергнуто ли значение запроса как данные: SQLSTATE класса 22 (data exception). */
internal val R2dbcException.isDataException: Boolean
    get() = sqlState?.startsWith("22") == true

/** Ошибка [ConstraintViolation], соответствующая исключению драйвера. */
internal fun R2dbcDataIntegrityViolationException.toConstraintViolation(): ConstraintViolation =
    ConstraintViolation(
        constraint = (this as? PostgresqlException)?.errorDetails?.constraintName?.orElse(null),
        message = message.orEmpty(),
    )
