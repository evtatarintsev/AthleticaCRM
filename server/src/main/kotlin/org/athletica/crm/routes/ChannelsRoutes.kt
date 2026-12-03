package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.ChannelsApi
import org.athletica.crm.api.generated.models.ChannelListResponse
import org.athletica.crm.api.generated.models.CreateChannelIntegrationRequest
import org.athletica.crm.api.generated.models.DeleteChannelIntegrationRequest
import org.athletica.crm.api.generated.models.NewChannelConfig
import org.athletica.crm.api.generated.models.NewChannelConfigSmsAeroSms
import org.athletica.crm.api.generated.models.NewChannelConfigSmscSms
import org.athletica.crm.api.generated.models.NewChannelConfigTelegramBot
import org.athletica.crm.api.generated.models.NewChannelConfigTwilioSms
import org.athletica.crm.api.generated.models.SetChannelEnabledRequest
import org.athletica.crm.api.generated.models.UpdateChannelIntegrationRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.domain.channels.ChannelConfigVerifier
import org.athletica.crm.domain.channels.ChannelIntegrations
import org.athletica.crm.read.ReadViews
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.channels.updateChannel

/**
 * Реализация [ChannelsApi]: интеграции каналов связи. Настройки нового канала и изменённые
 * учётные данные проверяются у провайдера через [verifier] до открытия транзакции;
 * включение и выключение канала провайдера не затрагивает.
 */
context(db: Database)
fun channelsApi(
    channels: ChannelIntegrations,
    verifier: ChannelConfigVerifier,
    views: ReadViews,
): ChannelsApi =
    object : ChannelsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): ChannelListResponse = db.transaction { views.channelList.list() }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateChannelIntegrationRequest) {
            val config = verifier.verified(body.config.toChannelConfig())
            db.transaction { channels.add(id = body.id, name = body.name, config = config) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateChannelIntegrationRequest) {
            updateChannel(channels, verifier, body.id, body.name, body.config)
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun setEnabled(call: RoutingCall, body: SetChannelEnabledRequest) {
            db.transaction { channels.setEnabled(body.id, body.enabled) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteChannelIntegrationRequest) {
            db.transaction { channels.remove(body.id) }
        }
    }

/** Доменный конфиг нового канала; имя Telegram-бота заполнит проверка у провайдера. */
private fun NewChannelConfig.toChannelConfig(): ChannelConfig =
    when (this) {
        is NewChannelConfigSmscSms -> ChannelConfig.SmscSms(login = login, password = password)
        is NewChannelConfigSmsAeroSms -> ChannelConfig.SmsAeroSms(email = email, apiKey = apiKey, sign = sign)
        is NewChannelConfigTelegramBot -> ChannelConfig.TelegramBot(botToken = botToken)
        is NewChannelConfigTwilioSms -> ChannelConfig.TwilioSms(accountSid = accountSid, authToken = authToken, from = from)
    }
