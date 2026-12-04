package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ReportsTableExportRequest(
    @SerialName("filter")
    val filter: ReportFilter = ReportFilter(),
    @SerialName("format")
    val format: ExportFormat = ExportFormat.CSV,
)
