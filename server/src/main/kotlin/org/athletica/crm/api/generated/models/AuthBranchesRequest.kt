package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AuthBranchesRequest(
    @SerialName("username")
    val username: String,
    @SerialName("password")
    val password: String,
)
