package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.TimeZoneId
import org.athletica.crm.core.money.Currency

@Serializable
data class SignUpRequest(
    @SerialName("companyName")
    val companyName: NonBlankName,
    @SerialName("userName")
    val userName: NonBlankName,
    @SerialName("login")
    val login: String,
    @SerialName("password")
    val password: String,
    @SerialName("timezone")
    val timezone: TimeZoneId,
    @SerialName("currency")
    val currency: Currency,
)
