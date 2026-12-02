package org.athletica.crm.core.errors

import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

/** Бросает ошибку из [error], если [condition] ложно; после вызова компилятор считает [condition] истинным. */
@OptIn(ExperimentalContracts::class)
inline fun ensure(
    condition: Boolean,
    error: () -> AppError,
) {
    contract { returns() implies condition }
    if (!condition) {
        throw error()
    }
}

/** Возвращает [value], если оно не `null`; иначе бросает ошибку из [error]. */
@OptIn(ExperimentalContracts::class)
inline fun <T : Any> ensureNotNull(
    value: T?,
    error: () -> AppError,
): T {
    contract { returns() implies (value != null) }
    return value ?: throw error()
}
