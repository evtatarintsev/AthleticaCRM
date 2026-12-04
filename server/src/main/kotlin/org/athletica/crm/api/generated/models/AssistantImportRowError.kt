package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class AssistantImportRowError {
    @SerialName("name_required")
    NAME_REQUIRED,
    @SerialName("gender_required")
    GENDER_REQUIRED,
    @SerialName("invalid_date")
    INVALID_DATE,
    @SerialName("invalid_contact")
    INVALID_CONTACT,
    @SerialName("invalid_field")
    INVALID_FIELD,
    @SerialName("field_required")
    FIELD_REQUIRED,
}
