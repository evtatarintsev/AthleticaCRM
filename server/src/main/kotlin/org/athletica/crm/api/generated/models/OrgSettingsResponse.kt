package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Currency

@Serializable
data class OrgSettingsResponse(
    @SerialName("name")
    val name: String,
    @SerialName("timezone")
    val timezone: String,
    @SerialName("currency")
    val currency: Currency,
)
