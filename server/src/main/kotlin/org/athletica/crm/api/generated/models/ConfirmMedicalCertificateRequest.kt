package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class ConfirmMedicalCertificateRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("validUntil")
    val validUntil: LocalDate,
)
