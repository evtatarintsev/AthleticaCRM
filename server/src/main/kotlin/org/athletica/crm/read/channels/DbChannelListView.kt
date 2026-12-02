package org.athletica.crm.read.channels

import io.r2dbc.spi.Row
import org.athletica.crm.api.generated.models.ChannelIntegrationSchema
import org.athletica.crm.api.generated.models.ChannelListResponse
import org.athletica.crm.api.generated.models.ChannelSettingsSchema
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaSmsAeroSms
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaSmscSms
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaTelegramBot
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaTwilioSms
import org.athletica.crm.api.generated.models.ChannelShareSchema
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.toChannelIntegrationId
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.core.messaging.toChannelConfig
import org.athletica.crm.core.secretMask
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid

/** Реализация [ChannelListView] поверх PostgreSQL. */
class DbChannelListView : ChannelListView {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun list(): ChannelListResponse =
        ChannelListResponse(
            tr
                .sql(
                    """
                    SELECT id, name, config::text AS config, enabled
                    FROM channel_integrations
                    WHERE org_id = :orgId
                    ORDER BY created_at
                    """.trimIndent(),
                )
                .bind("orgId", ctx.orgId)
                .list { row -> row.toSchema() },
        )

    /** Собирает элемент списка из строки выборки. */
    private fun Row.toSchema(): ChannelIntegrationSchema {
        val config = asString("config").toChannelConfig()
        return ChannelIntegrationSchema(
            id = asUuid("id").toChannelIntegrationId(),
            name = asString("name"),
            settings = config.settings(),
            enabled = asBoolean("enabled"),
            share = config.share(),
        )
    }

    /** Настройки провайдера для показа: токены — маской, пароль SMSC не передаётся. */
    private fun ChannelConfig.settings(): ChannelSettingsSchema =
        when (this) {
            is ChannelConfig.SmscSms -> ChannelSettingsSchemaSmscSms(login = login)
            is ChannelConfig.SmsAeroSms -> ChannelSettingsSchemaSmsAeroSms(email = email, sign = sign, apiKeyMask = apiKey.secretMask())
            is ChannelConfig.TelegramBot -> ChannelSettingsSchemaTelegramBot(tokenMask = botToken.secretMask(), botUsername = botUsername)
            is ChannelConfig.TwilioSms ->
                ChannelSettingsSchemaTwilioSms(accountSid = accountSid, authTokenMask = authToken.secretMask(), from = from)
        }

    /** Ссылка на бота для каналов-ботов с известным именем; `null` для остальных. */
    private fun ChannelConfig.share(): ChannelShareSchema? =
        when (this) {
            is ChannelConfig.TelegramBot -> botUsername.takeIf { it.isNotBlank() }?.let { ChannelShareSchema("https://t.me/$it") }
            is ChannelConfig.SmscSms, is ChannelConfig.SmsAeroSms, is ChannelConfig.TwilioSms -> null
        }
}
