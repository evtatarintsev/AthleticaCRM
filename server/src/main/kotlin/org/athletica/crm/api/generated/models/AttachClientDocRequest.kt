package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class AttachClientDocRequest(
    @SerialName("docId")
    val docId: ClientDocId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("uploadId")
    val uploadId: UploadId,
    @SerialName("name")
    val name: String,
)
