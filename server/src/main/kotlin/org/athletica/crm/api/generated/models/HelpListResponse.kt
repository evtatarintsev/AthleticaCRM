package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class HelpListResponse(
    @SerialName("sections")
    val sections: List<HelpSectionSchema>,
)
