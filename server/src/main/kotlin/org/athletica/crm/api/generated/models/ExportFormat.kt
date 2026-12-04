package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ExportFormat {
    @SerialName("csv")
    CSV,
    @SerialName("xlsx")
    XLSX,
}
