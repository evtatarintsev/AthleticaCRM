package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.DayOfWeek
import org.athletica.crm.core.entityids.HallId
import org.athletica.crm.core.time.Validity

@Serializable
data class ScheduleSlot(
    @SerialName("dayOfWeek")
    val dayOfWeek: DayOfWeek,
    @SerialName("startAt")
    val startAt: LocalTime,
    @SerialName("endAt")
    val endAt: LocalTime,
    @SerialName("hallId")
    val hallId: HallId,
    @SerialName("hallName")
    val hallName: String? = null,
    @SerialName("validity")
    val validity: Validity? = null,
)
