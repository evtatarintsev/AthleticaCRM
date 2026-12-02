package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class UploadInfoRequest(
    @SerialName("id")
    val id: UploadId,
)
