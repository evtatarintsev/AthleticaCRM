package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ChannelProviderSchema {
    @SerialName("smsc_sms")
    SMSC_SMS,
    @SerialName("sms_aero_sms")
    SMS_AERO_SMS,
    @SerialName("telegram_bot")
    TELEGRAM_BOT,
    @SerialName("twilio_sms")
    TWILIO_SMS,
}
