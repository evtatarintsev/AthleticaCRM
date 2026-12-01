package org.athletica.crm.domain.telegramgateway

import org.athletica.crm.domain.clientcontacts.PhoneDigits

/**
 * Отправка одноразовых кодов через аккаунт Telegram Gateway платформы.
 * Обращается к внешнему сервису, поэтому вызывается вне транзакции. Реализация — в `infra.telegram.gateway`.
 */
interface TelegramGateway {
    /**
     * Отправляет код [code] со сроком [ttl] на [phone]. Сначала проверяет, можно ли доставить код,
     * и платит за пару «проверка + отправка» один раз.
     */
    suspend fun send(phone: PhoneDigits, code: GatewayCode, ttl: GatewayCodeTtl): GatewayCodeResult
}

/** Исход отправки кода через Telegram Gateway. */
sealed interface GatewayCodeResult {
    /** Код отправлен; [requestId] — идентификатор запроса Gateway. */
    data class Sent(val requestId: String) : GatewayCodeResult

    /** На номер доставить нельзя; с баланса ничего не списано. */
    data object Undeliverable : GatewayCodeResult

    /** Gateway ответил ошибкой, не ответил или не настроен; [reason] — строка ошибки Gateway, `UNAVAILABLE` или `NOT_CONFIGURED`. */
    data class Failed(val reason: String) : GatewayCodeResult
}
