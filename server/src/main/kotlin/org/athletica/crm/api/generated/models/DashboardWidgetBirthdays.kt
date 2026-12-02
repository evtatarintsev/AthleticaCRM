package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DashboardWidgetId

@Serializable
@SerialName("birthdays")
data class DashboardWidgetBirthdays(
    @SerialName("id")
    val id: DashboardWidgetId,
    @SerialName("title")
    val title: String? = null,
    @SerialName("window")
    val window: BirthdayWindow = BirthdayWindow.TODAY,
    @SerialName("limit")
    val limit: Int = 10,
) : DashboardWidget
