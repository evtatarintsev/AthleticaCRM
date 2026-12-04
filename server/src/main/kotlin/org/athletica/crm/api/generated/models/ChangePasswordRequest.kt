package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ChangePasswordRequest(
    @SerialName("oldPassword")
    val oldPassword: String,
    @SerialName("newPassword")
    val newPassword: String,
)
