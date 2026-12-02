package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("smsc_sms")
data class NewChannelConfigSmscSms(
    @SerialName("login")
    val login: String,
    @SerialName("password")
    val password: String,
) : NewChannelConfig
