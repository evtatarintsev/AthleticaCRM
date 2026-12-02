package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class MedicalCertificateFilter {
    @SerialName("MISSING")
    MISSING,
    @SerialName("EXPIRING")
    EXPIRING,
    @SerialName("EXPIRED")
    EXPIRED,
    @SerialName("PENDING")
    PENDING,
}
