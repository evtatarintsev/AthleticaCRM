package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("telegram_bot")
data class ChannelSettingsSchemaTelegramBot(
    @SerialName("tokenMask")
    val tokenMask: String,
    @SerialName("botUsername")
    val botUsername: String,
) : ChannelSettingsSchema
