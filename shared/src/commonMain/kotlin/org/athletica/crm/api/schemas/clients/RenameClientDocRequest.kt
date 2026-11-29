package org.athletica.crm.api.schemas.clients

import kotlinx.serialization.Serializable
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId

/** Запрос на переименование документа клиента. */
@Serializable
data class RenameClientDocRequest(
    /** Клиент, которому принадлежит документ. */
    val clientId: ClientId,
    /** Переименовываемый документ. */
    val docId: ClientDocId,
    /** Новое название документа; пробелы по краям обрезаются на сервере. */
    val name: String,
)
