package org.athletica.crm.domain.clientapp.codes

import arrow.core.raise.context.Raise
import arrow.core.raise.context.either
import arrow.core.raise.context.raise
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
    context(raise: Raise<CodeDeliveryError>)
    override suspend fun send(
        phone: PhoneDigits,
        code: VerificationCode,
    ) {
        val gatewayCode = either { GatewayCode.from(code.value) }.getOrNull() ?: raise(CodeDeliveryError.Failed("INVALID_CODE"))
        val ttl = either { GatewayCodeTtl.from(CODE_TTL.inWholeSeconds.toInt()) }.getOrNull() ?: raise(CodeDeliveryError.Failed("INVALID_TTL"))
        when (val result = gateway.send(phone, gatewayCode, ttl)) {
            is GatewayCodeResult.Sent -> Unit
            GatewayCodeResult.Undeliverable -> raise(CodeDeliveryError.Undeliverable)
            is GatewayCodeResult.Failed -> raise(CodeDeliveryError.Failed(result.reason))
        }
    }
}
