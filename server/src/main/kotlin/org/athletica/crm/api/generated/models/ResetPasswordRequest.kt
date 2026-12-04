package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ResetPasswordRequest(
    @SerialName("token")
    val token: String,
    @SerialName("newPassword")
    val newPassword: String,
)
