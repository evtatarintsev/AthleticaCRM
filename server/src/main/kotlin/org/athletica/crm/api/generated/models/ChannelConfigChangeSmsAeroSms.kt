package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("sms_aero_sms")
data class ChannelConfigChangeSmsAeroSms(
    @SerialName("email")
    val email: String,
    @SerialName("apiKey")
    val apiKey: String?,
    @SerialName("sign")
    val sign: String,
) : ChannelConfigChange
