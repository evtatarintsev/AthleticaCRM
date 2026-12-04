package org.athletica.crm.api

import kotlinx.serialization.json.Json
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.modules.polymorphic
import kotlinx.serialization.modules.subclass
import org.athletica.crm.api.generated.models.ChannelConfigChange
import org.athletica.crm.api.generated.models.ChannelConfigChangeSmsAeroSms
import org.athletica.crm.api.generated.models.ChannelConfigChangeSmscSms
import org.athletica.crm.api.generated.models.ChannelConfigChangeTelegramBot
import org.athletica.crm.api.generated.models.ChannelConfigChangeTwilioSms
import org.athletica.crm.api.generated.models.ChannelSettingsSchema
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaSmsAeroSms
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaSmscSms
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaTelegramBot
import org.athletica.crm.api.generated.models.ChannelSettingsSchemaTwilioSms
import org.athletica.crm.api.generated.models.MessageSchema
import org.athletica.crm.api.generated.models.MessageSchemaInbound
import org.athletica.crm.api.generated.models.MessageSchemaOutbound
import org.athletica.crm.api.generated.models.NewChannelConfig
import org.athletica.crm.api.generated.models.NewChannelConfigSmsAeroSms
import org.athletica.crm.api.generated.models.NewChannelConfigSmscSms
import org.athletica.crm.api.generated.models.NewChannelConfigTelegramBot
import org.athletica.crm.api.generated.models.NewChannelConfigTwilioSms
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.messaging.ChannelConfig

/**
 * Модуль сериализаторов с явной регистрацией полиморфных подтипов,
 * которые сервер отдаёт как открытый полиморфизм ([kotlinx.serialization]
 * не находит такие сабтайпы автоматически и требует явной регистрации
 * в [SerializersModule]).
 */
val appSerializersModule =
    SerializersModule {
        polymorphic(CustomFieldValue::class) {
            subclass(CustomFieldValue.Text::class, CustomFieldValue.Text.serializer())
            subclass(CustomFieldValue.Number::class, CustomFieldValue.Number.serializer())
            subclass(CustomFieldValue.Bool::class, CustomFieldValue.Bool.serializer())
            subclass(CustomFieldValue.Date::class, CustomFieldValue.Date.serializer())
            subclass(CustomFieldValue.Select::class, CustomFieldValue.Select.serializer())
        }
        polymorphic(CustomFieldDefinition::class) {
            subclass(CustomFieldDefinition.Text::class, CustomFieldDefinition.Text.serializer())
            subclass(CustomFieldDefinition.Number::class, CustomFieldDefinition.Number.serializer())
            subclass(CustomFieldDefinition.Date::class, CustomFieldDefinition.Date.serializer())
            subclass(CustomFieldDefinition.Bool::class, CustomFieldDefinition.Bool.serializer())
            subclass(CustomFieldDefinition.Phone::class, CustomFieldDefinition.Phone.serializer())
            subclass(CustomFieldDefinition.Email::class, CustomFieldDefinition.Email.serializer())
            subclass(CustomFieldDefinition.Url::class, CustomFieldDefinition.Url.serializer())
            subclass(CustomFieldDefinition.Select::class, CustomFieldDefinition.Select.serializer())
        }
        polymorphic(MessageSchema::class) {
            subclass(MessageSchemaOutbound::class, MessageSchemaOutbound.serializer())
            subclass(MessageSchemaInbound::class, MessageSchemaInbound.serializer())
        }
        polymorphic(ChannelConfig::class) {
            subclass(ChannelConfig.TwilioSms::class, ChannelConfig.TwilioSms.serializer())
            subclass(ChannelConfig.SmscSms::class, ChannelConfig.SmscSms.serializer())
            subclass(ChannelConfig.SmsAeroSms::class, ChannelConfig.SmsAeroSms.serializer())
            subclass(ChannelConfig.TelegramBot::class, ChannelConfig.TelegramBot.serializer())
        }
        polymorphic(ChannelSettingsSchema::class) {
            subclass(ChannelSettingsSchemaTwilioSms::class, ChannelSettingsSchemaTwilioSms.serializer())
            subclass(ChannelSettingsSchemaSmscSms::class, ChannelSettingsSchemaSmscSms.serializer())
            subclass(ChannelSettingsSchemaSmsAeroSms::class, ChannelSettingsSchemaSmsAeroSms.serializer())
            subclass(ChannelSettingsSchemaTelegramBot::class, ChannelSettingsSchemaTelegramBot.serializer())
        }
        polymorphic(NewChannelConfig::class) {
            subclass(NewChannelConfigTwilioSms::class, NewChannelConfigTwilioSms.serializer())
            subclass(NewChannelConfigSmscSms::class, NewChannelConfigSmscSms.serializer())
            subclass(NewChannelConfigSmsAeroSms::class, NewChannelConfigSmsAeroSms.serializer())
            subclass(NewChannelConfigTelegramBot::class, NewChannelConfigTelegramBot.serializer())
        }
        polymorphic(ChannelConfigChange::class) {
            subclass(ChannelConfigChangeTwilioSms::class, ChannelConfigChangeTwilioSms.serializer())
            subclass(ChannelConfigChangeSmscSms::class, ChannelConfigChangeSmscSms.serializer())
            subclass(ChannelConfigChangeSmsAeroSms::class, ChannelConfigChangeSmsAeroSms.serializer())
            subclass(ChannelConfigChangeTelegramBot::class, ChannelConfigChangeTelegramBot.serializer())
        }
    }

/** Общий [Json] для сериализации схем API с зарегистрированными полиморфными подтипами. */
val appJson =
    Json {
        ignoreUnknownKeys = true
        serializersModule = appSerializersModule
    }
