package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class UploadResponse(
    @SerialName("id")
    val id: UploadId,
    @SerialName("url")
    val url: String,
    @SerialName("originalName")
    val originalName: String,
    @SerialName("contentType")
    val contentType: String,
    @SerialName("sizeBytes")
    val sizeBytes: Long,
)
