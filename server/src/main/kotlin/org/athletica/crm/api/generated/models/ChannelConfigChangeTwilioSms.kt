package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("twilio_sms")
data class ChannelConfigChangeTwilioSms(
    @SerialName("accountSid")
    val accountSid: String,
    @SerialName("authToken")
    val authToken: String?,
    @SerialName("from")
    val from: String,
) : ChannelConfigChange
