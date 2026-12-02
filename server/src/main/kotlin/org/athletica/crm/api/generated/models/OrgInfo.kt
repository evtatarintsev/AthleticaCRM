package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class OrgInfo(
    @SerialName("name")
    val name: String,
    @SerialName("balance")
    val balance: Money?,
    @SerialName("timezone")
    val timezone: String,
)
