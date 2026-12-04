package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class MembershipHistoryEntrySchema(
    @SerialName("id")
    val id: Uuid,
    @SerialName("occurredAt")
    val occurredAt: Instant,
    @SerialName("actorId")
    val actorId: EmployeeId?,
    @SerialName("actorName")
    val actorName: String?,
    @SerialName("event")
    val event: MembershipEventSchema,
)
