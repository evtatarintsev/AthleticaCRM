package org.athletica.crm.domain.clientapp.codes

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
    suspend fun send(
        phone: PhoneDigits,
        code: VerificationCode,
    )
}

/** Неудача доставки кода. Не бизнес-ошибка: клиенту не показывается, пишется в лог. */
sealed class CodeDeliveryError(code: String, message: String) : AppError(code, message) {
    /** На номер код не доставить: у номера нет Telegram. */
    class Undeliverable : CodeDeliveryError("CODE_UNDELIVERABLE", "Код нельзя доставить этим способом")

    /** Провайдер окончательно отказал в отправке. */
    data class Failed(
        /** Причина отказа для лога; без номера телефона и кода. */
        val reason: String,
    ) : CodeDeliveryError("CODE_DELIVERY_FAILED", reason)
}
