package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("smsc_sms")
data class ChannelSettingsSchemaSmscSms(
    @SerialName("login")
    val login: String,
) : ChannelSettingsSchema
