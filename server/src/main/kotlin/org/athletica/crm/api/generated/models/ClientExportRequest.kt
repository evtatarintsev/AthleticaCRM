package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientExportRequest(
    @SerialName("fields")
    val fields: List<String>,
)
