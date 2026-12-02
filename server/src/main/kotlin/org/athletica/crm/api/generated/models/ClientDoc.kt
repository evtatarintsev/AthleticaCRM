package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class ClientDoc(
    @SerialName("id")
    val id: ClientDocId,
    @SerialName("uploadId")
    val uploadId: UploadId,
    @SerialName("name")
    val name: String,
    @SerialName("createdAt")
    val createdAt: Instant,
)
