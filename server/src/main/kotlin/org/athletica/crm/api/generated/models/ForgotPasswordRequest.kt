package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ForgotPasswordRequest(
    @SerialName("email")
    val email: String,
)
