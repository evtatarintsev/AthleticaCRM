package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class AssistantImportRow(
    @SerialName("row")
    val row: Int,
    @SerialName("sheet")
    val sheet: String? = null,
    @SerialName("photo")
    val photo: Int? = null,
    @SerialName("line")
    val line: Int,
    @SerialName("status")
    val status: AssistantImportRowStatus,
    @SerialName("name")
    val name: String? = null,
    @SerialName("client")
    val client: AssistantClientPayload? = null,
    @SerialName("error")
    val error: AssistantImportRowError? = null,
    @SerialName("errorField")
    val errorField: String? = null,
    @SerialName("warnings")
    val warnings: List<AssistantImportWarning> = emptyList(),
    @SerialName("uncertainFields")
    val uncertainFields: List<String> = emptyList(),
    @SerialName("existingClientId")
    val existingClientId: ClientId? = null,
)
