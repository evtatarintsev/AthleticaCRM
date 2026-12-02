package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*

@Serializable
data class JournalAbsenceNoticeSchema(
    @SerialName("phone")
    val phone: String,
    @SerialName("createdAt")
    val createdAt: Instant,
)
