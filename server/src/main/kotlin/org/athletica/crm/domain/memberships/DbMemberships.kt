package org.athletica.crm.domain.memberships

import io.r2dbc.spi.Row
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.athletica.crm.core.PositiveInt
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.actingEmployeeId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.entityids.SaleItemId
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.entityids.TariffPlanId
import org.athletica.crm.core.entityids.toClientId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.core.entityids.toGroupId
import org.athletica.crm.core.entityids.toMembershipId
import org.athletica.crm.core.entityids.toSessionId
import org.athletica.crm.core.entityids.toTariffPlanId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.subscription.ActivationMode
import org.athletica.crm.core.subscription.ActivationReason
import org.athletica.crm.core.subscription.CloseMode
import org.athletica.crm.core.subscription.CloseReason
import org.athletica.crm.core.subscription.DurationUnit
import org.athletica.crm.domain.attendance.DbParticipations
import org.athletica.crm.domain.attendance.Participations
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstantOrNull
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asIntOrNull
import org.athletica.crm.storage.asLocalDate
import org.athletica.crm.storage.asLocalDateOrNull
import org.athletica.crm.storage.asMoney
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import org.athletica.crm.storage.asUuidOrNull
import org.athletica.crm.storage.sql.MembershipCandidateSql
import kotlin.time.Clock
import kotlin.uuid.Uuid

/**
 * R2DBC-реализация хранилища абонементов. Все запросы фильтруются по `org_id`.
 * Валюта цены берётся из контекста организации, отдельной колонки нет.
 */
class DbMemberships(private val clock: Clock, private val participations: Participations = DbParticipations()) : Memberships {
    context(ctx: RequestContext, tr: Transaction)
    override suspend fun issue(
        id: MembershipId,
        clientId: ClientId,
        tariffPlanId: TariffPlanId?,
        name: String,
        sessions: PositiveInt?,
        groupIds: List<GroupId>,
        duration: MembershipDuration,
        saleItemId: SaleItemId,
        activation: Activation,
        closeMode: CloseMode,
        issuedOn: LocalDate,
    ): Membership {
        if (tr.sql("SELECT i.id FROM sale_items i JOIN sales s ON s.id = i.sale_id WHERE i.id = :id AND s.org_id = :org AND s.client_id = :client AND i.kind = 'membership' AND s.cancelled_at IS NULL")
                .bind("id", saleItemId).bind("org", ctx.orgId).bind("client", clientId).firstOrNull { 1 } == null
        ) {
            throw CommonDomainError("SALE_ITEM_NOT_FOUND", Messages.MembershipSaleItemNotFound.localize())
        }
        if (tariffPlanId != null &&
            tr.sql("SELECT 1 FROM subscription_tariffs WHERE id = :id AND org_id = :orgId")
                .bind("id", tariffPlanId).bind("orgId", ctx.orgId).firstOrNull { 1 } == null
        ) {
            throw CommonDomainError("TARIFF_NOT_FOUND", Messages.MembershipTariffNotFound.localize())
        }
        val outcome = issueOutcome(activation, closeMode, sessions?.value, groupIds, issuedOn)
        val startDate = (outcome as? IssueOutcome.Active)?.startDate
        val endDate = startDate?.let { duration.endDateFrom(it) }
        val state = if (outcome is IssueOutcome.Active) MembershipState.ACTIVE else MembershipState.INACTIVE
        tr
            .sql(
                """
                INSERT INTO memberships
                    (id, org_id, client_id, tariff_plan_id, name, sessions_total, sessions_remaining,
                     start_date, end_date, sale_item_id, issued_by, state, activation_mode, activate_on,
                     activation_deadline, duration_value, duration_unit, close_mode, issued_on)
                VALUES (:id, :orgId, :clientId, :tariffPlanId, :name, :sessions, :sessions,
                        :startDate, :endDate, :saleItemId, :issuedBy, :state, :activationMode, :activateOn,
                        :deadline, :durationValue, :durationUnit, :closeMode, :issuedOn)
                """.trimIndent(),
            )
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .bind("clientId", clientId)
            .bind("tariffPlanId", tariffPlanId)
            .bind("name", name)
            .bind("sessions", sessions?.value)
            .bind("startDate", startDate)
            .bind("endDate", endDate)
            .bind("saleItemId", saleItemId)
            .bind("issuedBy", ctx.actingEmployeeId)
            .bind("state", state.name)
            .bind("activationMode", activation.mode.name)
            .bind("activateOn", (activation as? Activation.OnDate)?.date)
            .bind("deadline", (activation as? Activation.OnFirstVisit)?.deadline)
            .bind("durationValue", duration.value)
            .bind("durationUnit", duration.unit.name)
            .bind("closeMode", closeMode.name)
            .bind("issuedOn", issuedOn)
            .execute()
        val linked =
            tr
                .sql(
                    """
                    INSERT INTO membership_groups (membership_id, group_id)
                    SELECT :id, g.id FROM groups g WHERE g.id = ANY(:groupIds) AND g.org_id = :orgId
                    """.trimIndent(),
                )
                .bind("id", id)
                .bind("groupIds", groupIds.distinct())
                .bind("orgId", ctx.orgId)
                .execute()
        if (linked != groupIds.distinct().size.toLong()) {
            throw CommonDomainError("GROUP_NOT_FOUND", Messages.MembershipGroupNotFound.localize())
        }
        recordMembershipEvent(
            id,
            MembershipEventKind.ISSUED,
            buildJsonObject {
                put("activationMode", activation.mode.name)
                put("closeMode", closeMode.name)
                (activation as? Activation.OnDate)?.let { put("activateOn", it.date.toString()) }
                (activation as? Activation.OnFirstVisit)?.deadline?.let { put("activationDeadline", it.toString()) }
            },
        )
        if (startDate != null && endDate != null) {
            recordActivation(id, ActivationReason.ON_ISSUE, startDate, endDate)
        }
        return byId(id)
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun byId(id: MembershipId): Membership =
        tr
            .sql("$SELECT_MEMBERSHIP m WHERE m.id = :id AND m.org_id = :orgId FOR UPDATE OF m")
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .firstOrNull { it.toMembership() }
            ?: throw CommonDomainError("MEMBERSHIP_NOT_FOUND", Messages.MembershipNotFound.localize())

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun repayDebt(id: MembershipId, sessionIds: List<SessionId>, today: LocalDate): Membership {
        val ids = sessionIds.distinct()
        if (ids.isEmpty()) {
            throw CommonDomainError("DEBT_SESSIONS_REQUIRED", Messages.DebtSessionsRequired.localize())
        }
        val clientId =
            tr.sql("SELECT client_id FROM memberships WHERE id = :id AND org_id = :orgId")
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .firstOrNull { it.asUuid("client_id").toClientId() }
                ?: throw CommonDomainError("MEMBERSHIP_NOT_FOUND", Messages.MembershipNotFound.localize())
        // Сверка списаний тоже блокирует участие до абонемента.
        val locked = ids.sortedBy { it.value }.associateWith { participations.lock(it, clientId) }
        val membership = byId(id)
        if (membership !is DbActiveMembership) {
            if (membership is ClosedMembership && ids.any { activeDebit(it, clientId)?.membershipId == id }) {
                throw sessionAlreadyDebited()
            }
            throw CommonDomainError("MEMBERSHIP_NOT_ACTIVE", Messages.MembershipNotActive.localize())
        }
        val sessions =
            ids.map { sessionId ->
                val participation = locked[sessionId]
                if (participation == null || !membership.matchesParticipation(participation)) {
                    throw CommonDomainError("SESSION_NOT_UNPAID", Messages.SessionNotUnpaid.localize())
                }
                if (activeDebit(sessionId, clientId) != null) {
                    throw sessionAlreadyDebited()
                }
                participation
            }
        return membership.recordDebt(sessions, today)
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun debitCandidate(
        clientId: ClientId,
        groupId: GroupId,
        sessionDate: LocalDate,
        today: LocalDate,
    ): Membership? {
        repeat(CANDIDATE_ATTEMPTS) {
            val candidate =
                tr
                    .sql(
                        """
                        $SELECT_MEMBERSHIP m
                        WHERE ${MembershipCandidateSql.condition(":clientId", ":groupId", ":sessionDate", ":today")}
                        ORDER BY ${MembershipCandidateSql.order(":sessionDate", ":today")}
                        LIMIT 1
                        FOR UPDATE OF m
                        """.trimIndent(),
                    )
                    .bind("orgId", ctx.orgId)
                    .bind("clientId", clientId)
                    .bind("groupId", groupId)
                    .bind("sessionDate", sessionDate)
                    .bind("today", today)
                    .firstOrNull { it.toMembership() }
                    ?: return null
            if (candidate.isDebitCandidate(groupId, sessionDate, today)) {
                return candidate
            }
        }
        throw MembershipDebitConflict(
            "Абонемент клиента $clientId для занятия от $sessionDate перехвачен параллельными списаниями",
        )
    }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun activeDebit(sessionId: SessionId, clientId: ClientId): MembershipDebit? =
        tr
            .sql(
                """
                SELECT d.id, d.membership_id, d.client_id, d.session_id, s.date, d.kind
                FROM membership_debits d
                JOIN sessions s ON s.id = d.session_id
                WHERE d.session_id = :sessionId AND d.client_id = :clientId
                  AND d.org_id = :orgId AND d.reversed_at IS NULL
                """.trimIndent(),
            )
            .bind("sessionId", sessionId)
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .firstOrNull {
                MembershipDebit(
                    id = it.asUuid("id"),
                    membershipId = it.asUuid("membership_id").toMembershipId(),
                    clientId = it.asUuid("client_id").toClientId(),
                    sessionId = it.asUuid("session_id").toSessionId(),
                    sessionDate = it.asLocalDate("date"),
                    kind = DebitKind.valueOf(it.asString("kind")),
                )
            }

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun forClient(clientId: ClientId): List<Membership> =
        tr
            .sql("$SELECT_MEMBERSHIP m WHERE m.client_id = :clientId AND m.org_id = :orgId ORDER BY m.created_at DESC, m.id DESC")
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .list { it.toMembership() }

    /** Собирает доменный абонемент нужного состояния из строки результата. */
    context(ctx: RequestContext)
    private fun Row.toMembership(): Membership {
        val terms =
            StoredMembershipTerms(
                id = asUuid("id").toMembershipId(),
                clientId = asUuid("client_id").toClientId(),
                tariffPlanId = asUuidOrNull("tariff_plan_id")?.toTariffPlanId(),
                name = asString("name"),
                sessionsTotal = asIntOrNull("sessions_total"),
                duration = MembershipDuration(PositiveInt.from(asInt("duration_value")), DurationUnit.valueOf(asString("duration_unit"))),
                groups = groupsOf(asString("groups")),
                price = asMoney("price", ctx.currency),
                closeMode = CloseMode.valueOf(asString("close_mode")),
                issuedOn = asLocalDate("issued_on"),
                issuedBy = asUuidOrNull("issued_by")?.toEmployeeId(),
                clock = clock,
            )
        val remaining = asIntOrNull("sessions_remaining")
        val activation =
            when (ActivationMode.valueOf(asString("activation_mode"))) {
                ActivationMode.IMMEDIATE -> Activation.Immediate
                ActivationMode.ON_DATE -> Activation.OnDate(asLocalDate("activate_on"))
                ActivationMode.ON_FIRST_VISIT -> Activation.OnFirstVisit(asLocalDateOrNull("activation_deadline"))
            }
        return when (MembershipState.valueOf(asString("state"))) {
            MembershipState.INACTIVE ->
                when (activation) {
                    is Activation.OnDate -> DbInactiveOnDate(terms, activation, remaining)
                    is Activation.OnFirstVisit -> DbInactiveOnFirstVisit(terms, activation, remaining)
                    Activation.Immediate -> error("Абонемент ${terms.id} с активацией «сразу» не может быть неактивированным")
                }
            MembershipState.ACTIVE ->
                DbActiveMembership(
                    terms = terms,
                    activation = activation,
                    sessionsRemaining = remaining,
                    startDate = asLocalDate("start_date"),
                    endDate = asLocalDate("end_date"),
                    closeNotifiedAt = asInstantOrNull("close_notified_at"),
                    freeze =
                        asLocalDateOrNull("freeze_start")?.let {
                            MembershipFreeze(
                                start = it,
                                end = asLocalDate("freeze_end"),
                                reason = asString("freeze_reason"),
                                frozenBy = asUuidOrNull("freeze_by")?.toEmployeeId(),
                            )
                        },
                )
            MembershipState.CLOSED ->
                DbClosedMembership(
                    terms = terms,
                    activation = activation,
                    sessionsRemaining = remaining,
                    startDate = asLocalDate("start_date"),
                    endDate = asLocalDate("end_date"),
                    closedOn = asLocalDate("closed_on"),
                    closeReason = CloseReason.valueOf(asString("close_reason")),
                )
            MembershipState.REVOKED ->
                DbRevokedMembership(
                    terms = terms,
                    activation = activation,
                    sessionsRemaining = remaining,
                    startDate = asLocalDateOrNull("start_date"),
                    endDate = asLocalDateOrNull("end_date"),
                )
        }
    }

    /** Группы абонемента из JSON-массива `[{id, name}]`, собранного запросом. */
    private fun groupsOf(json: String): List<MembershipGroup> =
        Json.parseToJsonElement(json).jsonArray.map {
            val group = it.jsonObject
            MembershipGroup(
                id = Uuid.parse(group.getValue("id").jsonPrimitive.content).toGroupId(),
                name = group.getValue("name").jsonPrimitive.content,
            )
        }

    private companion object {
        /** Сколько раз подбор повторяется, если кандидата перехватила параллельная транзакция. */
        const val CANDIDATE_ATTEMPTS = 3

        /** Колонки абонемента, из которых собирается доменный тип. */
        const val SELECT_MEMBERSHIP =
            """
            SELECT id, client_id, tariff_plan_id, name, sessions_total, sessions_remaining,
                   start_date, end_date, (SELECT i.amount FROM sale_items i WHERE i.id = m.sale_item_id) AS price, issued_by, state, activation_mode, activate_on,
                   activation_deadline, duration_value, duration_unit, close_mode, issued_on,
                   close_notified_at, closed_on, close_reason, freeze_start, freeze_end, freeze_reason, freeze_by,
                   (SELECT COALESCE(json_agg(json_build_object('id', g.id, 'name', g.name) ORDER BY g.name, g.id), '[]')::text
                    FROM membership_groups mg JOIN groups g ON g.id = mg.group_id
                    WHERE mg.membership_id = m.id) AS groups
            FROM memberships
            """
    }
}
