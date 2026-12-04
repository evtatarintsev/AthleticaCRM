package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class MedicalCertificateSchema(
    @SerialName("state")
    val state: MedicalCertificateStateSchema,
    @SerialName("document")
    val document: UploadResponse? = null,
    @SerialName("pendingDocument")
    val pendingDocument: UploadResponse? = null,
)
