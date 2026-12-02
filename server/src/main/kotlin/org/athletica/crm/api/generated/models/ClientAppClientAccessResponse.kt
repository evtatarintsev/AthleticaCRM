package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppClientAccessResponse(
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("phones")
    val phones: List<ClientAppPhoneAccessSchema>,
)
