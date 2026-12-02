package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
@SerialName("group")
data class NotificationSubjectSchemaGroup(
    @SerialName("id")
    val id: GroupId,
) : NotificationSubjectSchema
