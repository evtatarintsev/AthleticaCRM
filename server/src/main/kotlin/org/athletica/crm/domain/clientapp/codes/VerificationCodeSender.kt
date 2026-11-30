package org.athletica.crm.domain.clientapp.codes

import arrow.core.raise.context.Raise
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.clientcontacts.PhoneDigits

/** Способ подтверждения входа в кабинет клиента: код в Telegram или звонок. Старые строки со способом `SMS` в коде не читаются. */
enum class CodeChannel { TELEGRAM, CALL }

/**
 * Порт доставки кода входа в Telegram с аккаунта платформы. Плательщика выбирает и исход записывает
 * [org.athletica.crm.usecases.clientapp.VerificationCodeDelivery]. Обращается к внешним сервисам,
 * поэтому вызывается вне транзакции.
 */
interface VerificationCodeSender {
    /** Отправляет [code] на [phone]; неудача — [CodeDeliveryError]. */
    context(raise: Raise<CodeDeliveryError>)
    suspend fun send(
        phone: PhoneDigits,
        code: VerificationCode,
    )
}

/** Неудача доставки кода. Не бизнес-ошибка: клиенту не показывается, пишется в лог. */
sealed interface CodeDeliveryError : AppError {
    /** На номер код не доставить: у номера нет Telegram. */
    data object Undeliverable : CodeDeliveryError {
        override val code = "CODE_UNDELIVERABLE"
        override val message = "Код нельзя доставить этим способом"
    }

    /** Провайдер окончательно отказал в отправке. */
    data class Failed(
        /** Причина отказа для лога; без номера телефона и кода. */
        val reason: String,
    ) : CodeDeliveryError {
        override val code = "CODE_DELIVERY_FAILED"
        override val message = reason
    }
}
