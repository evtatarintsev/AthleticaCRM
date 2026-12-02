package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class EmployeeRole(
    @SerialName("id")
    val id: Uuid,
    @SerialName("name")
    val name: String,
)
