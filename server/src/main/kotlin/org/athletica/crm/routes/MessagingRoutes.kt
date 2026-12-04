package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.MessagingApi
import org.athletica.crm.api.generated.models.AssignChatRequest
import org.athletica.crm.api.generated.models.ClientChannelsResponse
import org.athletica.crm.api.generated.models.ConversationResponse
import org.athletica.crm.api.generated.models.InboxCounterResponse
import org.athletica.crm.api.generated.models.InboxFilterSchema
import org.athletica.crm.api.generated.models.InboxListResponse
import org.athletica.crm.api.generated.models.MarkConversationReadRequest
import org.athletica.crm.api.generated.models.SendMessageRequest
import org.athletica.crm.api.generated.models.TriageChatMessagesResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.domain.channels.ChannelIntegrations
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.conversations.ConversationReadStates
import org.athletica.crm.domain.conversations.Conversations
import org.athletica.crm.domain.messagedelivery.Deliveries
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.messaging.InboxQuery
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.messaging.InboundStores
import org.athletica.crm.usecases.messaging.assignChat
import org.athletica.crm.usecases.messaging.markConversationRead
import org.athletica.crm.usecases.messaging.sendMessage
import kotlin.time.Instant

/** Реализация [MessagingApi]: диалоги с клиентами, отправка сообщений, «Входящие» и разбор входящих. */
context(db: Database)
fun messagingApi(
    channels: ChannelIntegrations,
    conversations: Conversations,
    readStates: ConversationReadStates,
    clients: Clients,
    deliveries: Deliveries,
    inbound: InboundStores,
    views: ReadViews,
): MessagingApi =
    object : MessagingApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun conversation(call: RoutingCall, clientId: ClientId): ConversationResponse = db.transaction { views.conversation.messages(clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun channels(call: RoutingCall, clientId: ClientId): ClientChannelsResponse = db.transaction { views.clientChannels.list(clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun send(call: RoutingCall, body: SendMessageRequest): ConversationResponse =
            db.transaction {
                sendMessage(body, channels, conversations, deliveries)
                views.conversation.messages(body.clientId)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun conversationRead(call: RoutingCall, body: MarkConversationReadRequest) {
            val upTo =
                Instant.parseOrNull(body.upTo)
                    ?: throw CommonDomainError("INVALID_TIMESTAMP", Messages.InvalidTimestamp.localize())
            db.transaction { markConversationRead(body.clientId, upTo, clients, conversations, readStates) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun inboxList(
            call: RoutingCall,
            filter: InboxFilterSchema,
            limit: Int,
            offset: Int,
        ): InboxListResponse {
            val query = InboxQuery(filter = filter, limit = limit.coerceIn(1, MAX_INBOX_PAGE_SIZE), offset = offset.coerceAtLeast(0))
            return db.transaction { views.inbox.list(query) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun inboxCounter(call: RoutingCall): InboxCounterResponse = db.transaction { views.inbox.counter() }

        context(ctx: EmployeeRequestContext)
        override suspend fun triageChat(call: RoutingCall, integrationId: ChannelIntegrationId, address: String): TriageChatMessagesResponse = db.transaction { views.triageChat.messages(integrationId, address) }

        context(ctx: EmployeeRequestContext)
        override suspend fun triageAssign(call: RoutingCall, body: AssignChatRequest) {
            db.transaction { assignChat(body.integrationId, body.address, body.clientId, inbound) }
        }
    }

/** Максимальный размер страницы «Входящих». */
private const val MAX_INBOX_PAGE_SIZE = 100
