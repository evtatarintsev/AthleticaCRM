package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class InboxFilterSchema {
    @SerialName("ALL")
    ALL,
    @SerialName("UNREAD")
    UNREAD,
    @SerialName("UNRESOLVED")
    UNRESOLVED,
}
