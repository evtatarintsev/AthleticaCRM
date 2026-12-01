package org.athletica.crm.read.messaging

import org.athletica.crm.api.schemas.messaging.ConversationResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.storage.Transaction

fun interface ConversationView {
    /** Сообщения клиента по всем каналам, от старых к новым. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun messages(clientId: ClientId): ConversationResponse
}
