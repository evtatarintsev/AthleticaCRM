package org.athletica.infra.telegram.gateway

import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.telegramgateway.GatewayCode
import org.athletica.crm.domain.telegramgateway.GatewayCodeResult
import org.athletica.crm.domain.telegramgateway.GatewayCodeTtl
import org.athletica.crm.domain.telegramgateway.TelegramGateway
import org.slf4j.LoggerFactory

/**
 * [TelegramGateway] поверх Gateway API [api] с токеном [token] аккаунта платформы из конфигурации.
 * Пустой токен — исход «ошибка: не настроено» без обращения к Telegram.
 * В журнал пишутся причина и последние 4 цифры номера; код и токен — никогда.
 */
class ProviderTelegramGateway(
    private val api: TelegramGatewayApi,
    private val token: String,
) : TelegramGateway {
    private val logger = LoggerFactory.getLogger(ProviderTelegramGateway::class.java)

    override suspend fun send(phone: PhoneDigits, code: GatewayCode, ttl: GatewayCodeTtl): GatewayCodeResult {
        if (token.isBlank()) {
            return failed(phone, NOT_CONFIGURED)
        }
        val check =
            when (val result = api.checkSendAbility(token, phone)) {
                is GatewayResult.Ok -> result
                is GatewayResult.Error ->
                    return if (result.error == ACCESS_TOKEN_INVALID) {
                        failed(phone, result.error)
                    } else {
                        logger.info("Telegram Gateway: на номер *{} доставить нельзя ({})", phone.tail, result.error)
                        GatewayCodeResult.Undeliverable
                    }
                GatewayResult.Unavailable -> return failed(phone, UNAVAILABLE)
            }
        return when (val sent = api.sendVerificationMessage(token, phone, check.requestId, code, ttl)) {
            is GatewayResult.Ok -> GatewayCodeResult.Sent(sent.requestId)
            is GatewayResult.Error -> failed(phone, sent.error)
            GatewayResult.Unavailable -> failed(phone, UNAVAILABLE)
        }
    }

    /** Исход «ошибка» с причиной [reason]; пишет её в журнал с концом номера [phone]. */
    private fun failed(phone: PhoneDigits, reason: String): GatewayCodeResult.Failed {
        logger.error("Telegram Gateway: код на *{} не отправлен ({})", phone.tail, reason)
        return GatewayCodeResult.Failed(reason)
    }

    private companion object {
        /** Строка ошибки Gateway о недействительном токене. */
        const val ACCESS_TOKEN_INVALID = "ACCESS_TOKEN_INVALID"

        /** Причина исхода «ошибка», когда Gateway не ответил. */
        const val UNAVAILABLE = "UNAVAILABLE"

        /** Причина исхода «ошибка», когда токен платформы не задан. */
        const val NOT_CONFIGURED = "NOT_CONFIGURED"
    }
}

/** Последние 4 цифры номера — для журнала. */
private val PhoneDigits.tail: String get() = value.takeLast(4)
