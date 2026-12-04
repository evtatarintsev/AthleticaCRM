package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class EmployeeAccessStatus {
    @SerialName("NO_ACCESS")
    NO_ACCESS,
    @SerialName("INVITED")
    INVITED,
    @SerialName("ACTIVE")
    ACTIVE,
    @SerialName("BLOCKED")
    BLOCKED,
}
