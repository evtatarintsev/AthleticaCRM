package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DashboardWidgetId

@Serializable
@SerialName("unclosedSessions")
data class DashboardWidgetUnclosedSessions(
    @SerialName("id")
    val id: DashboardWidgetId,
    @SerialName("title")
    val title: String? = null,
    @SerialName("limit")
    val limit: Int = 10,
) : DashboardWidget
