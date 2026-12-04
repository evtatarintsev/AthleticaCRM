package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ClientSortField {
    @SerialName("NAME")
    NAME,
    @SerialName("BALANCE")
    BALANCE,
    @SerialName("BIRTHDAY")
    BIRTHDAY,
    @SerialName("NEXT_BIRTHDAY")
    NEXT_BIRTHDAY,
    @SerialName("MEDICAL_CERTIFICATE")
    MEDICAL_CERTIFICATE,
}
