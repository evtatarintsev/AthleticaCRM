package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.BranchId

@Serializable
data class ReportFilter(
    @SerialName("period")
    val period: ReportPeriodKind = ReportPeriodKind.MONTH,
    @SerialName("from")
    val from: LocalDate? = null,
    @SerialName("to")
    val to: LocalDate? = null,
    @SerialName("compare")
    val compare: ReportCompareMode = ReportCompareMode.DAYS_BEFORE,
    @SerialName("branchId")
    val branchId: BranchId? = null,
)
