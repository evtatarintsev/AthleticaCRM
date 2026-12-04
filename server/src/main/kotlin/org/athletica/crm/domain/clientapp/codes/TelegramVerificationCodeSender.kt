package org.athletica.crm.domain.clientapp.codes

import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.domain.clientapp.auth.CODE_TTL
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.telegramgateway.GatewayCode
import org.athletica.crm.domain.telegramgateway.GatewayCodeResult
import org.athletica.crm.domain.telegramgateway.GatewayCodeTtl
import org.athletica.crm.domain.telegramgateway.TelegramGateway

/** Отправитель кода в Telegram через Telegram Gateway платформы [gateway]. */
class TelegramVerificationCodeSender(
    private val gateway: TelegramGateway,
) : VerificationCodeSender {
    override suspend fun send(
        phone: PhoneDigits,
        code: VerificationCode,
    ) {
        val gatewayCode = orFailed("INVALID_CODE") { GatewayCode.from(code.value) }
        val ttl = orFailed("INVALID_TTL") { GatewayCodeTtl.from(CODE_TTL.inWholeSeconds.toInt()) }
        when (val result = gateway.send(phone, gatewayCode, ttl)) {
            is GatewayCodeResult.Sent -> Unit
            GatewayCodeResult.Undeliverable -> throw CodeDeliveryError.Undeliverable()
            is GatewayCodeResult.Failed -> throw CodeDeliveryError.Failed(result.reason)
        }
    }

    /** Результат [block]; отказ умного конструктора становится [CodeDeliveryError.Failed] с причиной [reason]. */
    private inline fun <T> orFailed(reason: String, block: () -> T): T =
        try {
            block()
        } catch (_: DomainError) {
            throw CodeDeliveryError.Failed(reason)
        }
}
