package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("telegram_bot")
data class ChannelConfigChangeTelegramBot(
    @SerialName("botToken")
    val botToken: String?,
) : ChannelConfigChange
