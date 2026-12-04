package org.athletica.crm.domain.conversations

import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.ConversationId
import org.athletica.crm.core.entityids.toConversationId
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asUuid
import kotlin.time.Clock

/** Реализация репозитория диалогов на PostgreSQL через R2DBC; время сообщений — по [clock]. */
class DbConversations(private val clock: Clock) : Conversations {
    context(ctx: RequestContext, tr: Transaction)
    override suspend fun forClient(clientId: ClientId): Conversation {
        val existing = byClient(clientId)
        if (existing != null) {
            return existing
        }

        val id = ConversationId.new()
        tr.sql(
            """
            INSERT INTO conversations (id, org_id, client_id)
            VALUES (:id, :orgId, :clientId)
            ON CONFLICT (org_id, client_id) DO NOTHING
            """.trimIndent(),
        )
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .bind("clientId", clientId)
            .execute()

        return byClient(clientId)!!
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun byClient(clientId: ClientId): Conversation? =
        tr.sql("SELECT id FROM conversations WHERE client_id = :clientId AND org_id = :orgId")
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .firstOrNull { row ->
                DbConversation(
                    id = row.asUuid("id").toConversationId(),
                    clock = clock,
                )
            }
}
