package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppMedicalCertificateResponse(
    @SerialName("certificate")
    val certificate: MedicalCertificateSchema?,
)
