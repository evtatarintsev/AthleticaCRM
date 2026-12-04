package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("telegram_bot")
data class NewChannelConfigTelegramBot(
    @SerialName("botToken")
    val botToken: String,
) : NewChannelConfig
