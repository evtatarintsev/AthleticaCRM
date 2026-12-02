package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class UpdateMeRequest(
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
)
