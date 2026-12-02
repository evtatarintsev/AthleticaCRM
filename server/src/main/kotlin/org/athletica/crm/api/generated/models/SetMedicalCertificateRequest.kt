package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class SetMedicalCertificateRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("validUntil")
    val validUntil: LocalDate,
    @SerialName("uploadId")
    val uploadId: UploadId? = null,
)
