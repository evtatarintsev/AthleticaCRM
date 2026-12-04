package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppHomeResponse(
    @SerialName("clientName")
    val clientName: String,
    @SerialName("orgName")
    val orgName: String,
)
