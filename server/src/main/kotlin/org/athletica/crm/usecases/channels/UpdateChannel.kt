package org.athletica.crm.usecases.channels

import org.athletica.crm.api.generated.models.ChannelConfigChange
import org.athletica.crm.api.generated.models.ChannelConfigChangeSmsAeroSms
import org.athletica.crm.api.generated.models.ChannelConfigChangeSmscSms
import org.athletica.crm.api.generated.models.ChannelConfigChangeTelegramBot
import org.athletica.crm.api.generated.models.ChannelConfigChangeTwilioSms
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.domain.channels.ChannelConfigVerifier
import org.athletica.crm.domain.channels.ChannelIntegrations
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Database

/**
 * Меняет имя интеграции [id] на [name] и её настройки провайдера по частичному изменению [change].
 * Не переданные секреты берутся из сохранённого конфига. У провайдера через [verifier] конфиг
 * проверяется только если учётные данные изменились, и вне транзакции: сетевой запрос не держит
 * соединение пула. Включённость интеграции не меняется.
 */
context(db: Database, ctx: EmployeeRequestContext)
suspend fun updateChannel(
    channels: ChannelIntegrations,
    verifier: ChannelConfigVerifier,
    id: ChannelIntegrationId,
    name: NonBlankName,
    change: ChannelConfigChange,
) {
    val current = db.transaction { channels.config(id) }
    val merged = change.mergedInto(current)
    val config =
        if (merged == current) {
            merged
        } else {
            verifier.verified(merged)
        }
    db.transaction { channels.update(id, name, config) }
}

/**
 * Сохранённый конфиг [current] с полями из изменения; секрет `null` остаётся сохранённым, имя
 * Telegram-бота — тоже (при новом токене его обновит проверка). `CHANNEL_PROVIDER_MISMATCH`,
 * если провайдер изменения отличается от сохранённого.
 */
context(ctx: RequestContext)
fun ChannelConfigChange.mergedInto(current: ChannelConfig): ChannelConfig =
    when (this) {
        is ChannelConfigChangeSmscSms ->
            when (current) {
                is ChannelConfig.SmscSms -> current.copy(login = login, password = password ?: current.password)
                is ChannelConfig.SmsAeroSms, is ChannelConfig.TelegramBot, is ChannelConfig.TwilioSms -> throw providerMismatch()
            }
        is ChannelConfigChangeSmsAeroSms ->
            when (current) {
                is ChannelConfig.SmsAeroSms -> current.copy(email = email, apiKey = apiKey ?: current.apiKey, sign = sign)
                is ChannelConfig.SmscSms, is ChannelConfig.TelegramBot, is ChannelConfig.TwilioSms -> throw providerMismatch()
            }
        is ChannelConfigChangeTelegramBot ->
            when (current) {
                is ChannelConfig.TelegramBot -> current.copy(botToken = botToken ?: current.botToken)
                is ChannelConfig.SmscSms, is ChannelConfig.SmsAeroSms, is ChannelConfig.TwilioSms -> throw providerMismatch()
            }
        is ChannelConfigChangeTwilioSms ->
            when (current) {
                is ChannelConfig.TwilioSms ->
                    current.copy(accountSid = accountSid, authToken = authToken ?: current.authToken, from = from)
                is ChannelConfig.SmscSms, is ChannelConfig.SmsAeroSms, is ChannelConfig.TelegramBot -> throw providerMismatch()
            }
    }

/** Ошибка «провайдера канала изменить нельзя». */
context(ctx: RequestContext)
private fun providerMismatch(): CommonDomainError = CommonDomainError("CHANNEL_PROVIDER_MISMATCH", Messages.ChannelProviderMismatch.localize())
