package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("inactive")
data class MembershipStateSchemaInactive(
    @SerialName("activateOn")
    val activateOn: LocalDate?,
) : MembershipStateSchema
