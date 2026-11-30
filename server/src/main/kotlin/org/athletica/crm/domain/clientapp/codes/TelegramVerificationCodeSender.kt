package org.athletica.crm.domain.clientapp.codes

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
        val gatewayCode = GatewayCode.from(code.value)
        val ttl = GatewayCodeTtl.from(CODE_TTL.inWholeSeconds.toInt())
        when (val result = gateway.send(phone, gatewayCode, ttl)) {
            is GatewayCodeResult.Sent -> Unit
            GatewayCodeResult.Undeliverable -> throw CodeDeliveryError.Undeliverable()
            is GatewayCodeResult.Failed -> throw CodeDeliveryError.Failed(result.reason)
        }
    }
}
