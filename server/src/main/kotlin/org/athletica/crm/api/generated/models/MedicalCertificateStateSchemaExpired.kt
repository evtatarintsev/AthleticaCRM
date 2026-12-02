package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("expired")
data class MedicalCertificateStateSchemaExpired(
    @SerialName("until")
    val until: LocalDate,
) : MedicalCertificateStateSchema
