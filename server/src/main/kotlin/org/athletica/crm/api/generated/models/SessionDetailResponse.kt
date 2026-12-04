package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.HallId
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.sessions.SessionStatus

@Serializable
data class SessionDetailResponse(
    @SerialName("id")
    val id: SessionId,
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("groupName")
    val groupName: String,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("hallId")
    val hallId: HallId,
    @SerialName("status")
    val status: SessionStatus,
    @SerialName("isManual")
    val isManual: Boolean,
    @SerialName("isRescheduled")
    val isRescheduled: Boolean,
    @SerialName("notes")
    val notes: String?,
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId> = emptyList(),
    @SerialName("isEmployeeAssignmentOverridden")
    val isEmployeeAssignmentOverridden: Boolean = false,
)
