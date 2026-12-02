package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("twilio_sms")
data class ChannelSettingsSchemaTwilioSms(
    @SerialName("accountSid")
    val accountSid: String,
    @SerialName("authTokenMask")
    val authTokenMask: String,
    @SerialName("from")
    val from: String,
) : ChannelSettingsSchema
