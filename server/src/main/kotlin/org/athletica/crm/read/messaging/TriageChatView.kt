package org.athletica.crm.read.messaging

import org.athletica.crm.api.schemas.messaging.TriageChatMessagesResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.storage.Transaction

/** Read-проекция сообщений одного неразобранного чата для страницы «Входящие». */
interface TriageChatView {
    /** Неразобранные сообщения чата [address] интеграции [integrationId] в порядке получения. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun messages(integrationId: ChannelIntegrationId, address: String): TriageChatMessagesResponse
}
