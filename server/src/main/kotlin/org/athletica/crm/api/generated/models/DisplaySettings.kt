package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class DisplaySettings(
    @SerialName("clients")
    val clients: ClientsDisplaySettings = ClientsDisplaySettings(),
    @SerialName("groups")
    val groups: GroupsDisplaySettings = GroupsDisplaySettings(),
    @SerialName("employees")
    val employees: EmployeesDisplaySettings = EmployeesDisplaySettings(),
    @SerialName("tasks")
    val tasks: TasksDisplaySettings = TasksDisplaySettings(),
    @SerialName("dashboard")
    val dashboard: DashboardSettings = DashboardSettings(),
)
