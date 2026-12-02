package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("sms_aero_sms")
data class ChannelSettingsSchemaSmsAeroSms(
    @SerialName("email")
    val email: String,
    @SerialName("sign")
    val sign: String,
    @SerialName("apiKeyMask")
    val apiKeyMask: String,
) : ChannelSettingsSchema
