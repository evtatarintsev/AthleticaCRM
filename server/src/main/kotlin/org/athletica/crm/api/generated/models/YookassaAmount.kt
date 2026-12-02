package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class YookassaAmount(
    @SerialName("value")
    val value: String,
    @SerialName("currency")
    val currency: String,
)
