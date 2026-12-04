package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.tasks.TaskStatus

@Serializable
data class TaskListRequest(
    @SerialName("onlyMine")
    val onlyMine: Boolean = false,
    @SerialName("statuses")
    val statuses: List<TaskStatus> = emptyList(),
    @SerialName("dueDateFrom")
    val dueDateFrom: Instant? = null,
    @SerialName("dueDateTo")
    val dueDateTo: Instant? = null,
    @SerialName("clientId")
    val clientId: ClientId? = null,
    @SerialName("searchText")
    val searchText: String? = null,
    @SerialName("limit")
    val limit: Int = 50,
    @SerialName("offset")
    val offset: Int = 0,
)
