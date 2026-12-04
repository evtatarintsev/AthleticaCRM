package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("valid")
data class MedicalCertificateStateSchemaValid(
    @SerialName("until")
    val until: LocalDate,
    @SerialName("expiringSoon")
    val expiringSoon: Boolean,
) : MedicalCertificateStateSchema
