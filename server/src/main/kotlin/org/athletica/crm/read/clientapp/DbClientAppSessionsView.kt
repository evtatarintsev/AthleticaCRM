package org.athletica.crm.read.clientapp

import org.athletica.crm.api.schemas.clientapp.ClientAppSessionSchema
import org.athletica.crm.api.schemas.clientapp.ClientAppSessionsResponse
import org.athletica.crm.core.ClientAccountContext
import org.athletica.crm.core.entityids.toClientAppSessionId
import org.athletica.crm.read.auth.userAgentInfo
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asStringOrNull
import org.athletica.crm.storage.asUuidOrNull

/**
 * [ClientAppSessionsView] одним SQL: действующий аккаунт с присоединёнными сеансами — строка без сеанса значит,
 * что активных сеансов нет. Браузер и ОС — из `User-Agent`.
 */
class DbClientAppSessionsView : ClientAppSessionsView {
    context(ctx: ClientAccountContext, tr: Transaction)
    override suspend fun sessions(query: ClientAppSessionsQuery): ClientAppSessionsResponse {
        val rows =
            tr.sql(
                """
                SELECT acc.phone_digits, s.id, s.user_agent, s.ip, s.created_at, s.last_seen_at
                FROM client_app_accounts acc
                LEFT JOIN client_app_sessions s ON s.account_id = acc.id AND s.last_seen_at > :since
                WHERE acc.id = :accountId AND acc.deleted_at IS NULL
                ORDER BY s.last_seen_at DESC, s.id
                """.trimIndent(),
            )
                .bind("accountId", ctx.accountId)
                .bind("since", query.now - query.maxIdle)
                .list { row ->
                    row.asString("phone_digits") to
                        row.asUuidOrNull("id")?.toClientAppSessionId()?.let { id ->
                            val device = userAgentInfo(row.asStringOrNull("user_agent"))
                            ClientAppSessionSchema(
                                id = id,
                                browser = device.browser,
                                os = device.os,
                                platform = device.platform,
                                ip = row.asStringOrNull("ip"),
                                createdAt = row.asInstant("created_at"),
                                lastSeenAt = row.asInstant("last_seen_at"),
                                current = id == ctx.sessionId,
                            )
                        }
                }
        return ClientAppSessionsResponse(rows.mapNotNull { it.second }, rows.firstOrNull()?.first.orEmpty())
    }
}
