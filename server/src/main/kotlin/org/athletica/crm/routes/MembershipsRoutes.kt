package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.MembershipsApi
import org.athletica.crm.api.generated.models.CloseMembershipRequest
import org.athletica.crm.api.generated.models.ExtendMembershipRequest
import org.athletica.crm.api.generated.models.FreezeMembershipRequest
import org.athletica.crm.api.generated.models.IssueMembershipRequest
import org.athletica.crm.api.generated.models.MembershipFreezeSchema
import org.athletica.crm.api.generated.models.MembershipGroupSchema
import org.athletica.crm.api.generated.models.MembershipHistoryRequest
import org.athletica.crm.api.generated.models.MembershipHistoryResponse
import org.athletica.crm.api.generated.models.MembershipListRequest
import org.athletica.crm.api.generated.models.MembershipListResponse
import org.athletica.crm.api.generated.models.MembershipSaleSchema
import org.athletica.crm.api.generated.models.MembershipSchema
import org.athletica.crm.api.generated.models.MembershipStateSchema
import org.athletica.crm.api.generated.models.MembershipStateSchemaActive
import org.athletica.crm.api.generated.models.MembershipStateSchemaClosed
import org.athletica.crm.api.generated.models.MembershipStateSchemaInactive
import org.athletica.crm.api.generated.models.MembershipStateSchemaRevoked
import org.athletica.crm.api.generated.models.RepayDebtRequest
import org.athletica.crm.api.generated.models.RevokeMembershipRequest
import org.athletica.crm.api.generated.models.UnfreezeMembershipRequest
import org.athletica.crm.api.generated.models.UnpaidSessionsRequest
import org.athletica.crm.api.generated.models.UnpaidSessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.subscription.ActivationMode
import org.athletica.crm.domain.memberships.Activation
import org.athletica.crm.domain.memberships.ActiveMembership
import org.athletica.crm.domain.memberships.ClosedMembership
import org.athletica.crm.domain.memberships.InactiveMembership
import org.athletica.crm.domain.memberships.Membership
import org.athletica.crm.domain.memberships.MembershipDuration
import org.athletica.crm.domain.memberships.Memberships
import org.athletica.crm.domain.memberships.RevokedMembership
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.domain.sales.Sales
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.finance.ClientPayments
import org.athletica.crm.usecases.memberships.closeMembership
import org.athletica.crm.usecases.memberships.extendMembership
import org.athletica.crm.usecases.memberships.freezeMembership
import org.athletica.crm.usecases.memberships.issueMembership
import org.athletica.crm.usecases.memberships.revokeMembership
import org.athletica.crm.usecases.memberships.unfreezeMembership

/** Реализация [MembershipsApi]: выданные абонементы; «сегодня» — по часовому поясу организации из [calendar]. */
context(db: Database)
fun membershipsApi(
    memberships: Memberships,
    calendar: OrgCalendar,
    views: ReadViews,
    payments: ClientPayments,
    sales: Sales,
): MembershipsApi =
    object : MembershipsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun issue(call: RoutingCall, body: IssueMembershipRequest) {
            db.transaction {
                val saleId = SaleId.new()
                issueMembership(
                    memberships = memberships,
                    id = body.id,
                    clientId = body.clientId,
                    tariffPlanId = body.tariffPlanId,
                    name = body.name,
                    sessions = body.sessions,
                    groupIds = body.groupIds,
                    duration = MembershipDuration(body.durationValue, body.durationUnit),
                    price = body.price,
                    activation = body.activation(),
                    closeMode = body.closeMode,
                    issuedOn = calendar.today(),
                    saleId = saleId,
                    sales = sales,
                )
                body.payment?.let { payments.pay(saleId, body.clientId, it, calendar.today()) }
            }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, body: MembershipListRequest): MembershipListResponse =
            db.transaction {
                val today = calendar.today()
                val saleStates = views.membershipSales.byClient(body.clientId)
                memberships
                    .forClient(body.clientId)
                    .map { it.toSchema(today, checkNotNull(saleStates[it.id])) }
                    .let { MembershipListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun history(call: RoutingCall, body: MembershipHistoryRequest): MembershipHistoryResponse = db.transaction { views.membershipHistory.byMembership(body.membershipId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun close(call: RoutingCall, body: CloseMembershipRequest) {
            db.transaction { closeMembership(memberships, calendar, body.membershipId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun unpaidSessions(call: RoutingCall, body: UnpaidSessionsRequest): UnpaidSessionsResponse = db.transaction { views.unpaidSessions.byMembership(body.membershipId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun repayDebt(call: RoutingCall, body: RepayDebtRequest) {
            db.transaction { memberships.repayDebt(body.membershipId, body.sessionIds, calendar.today()) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun revoke(call: RoutingCall, body: RevokeMembershipRequest) {
            db.transaction { revokeMembership(memberships, body.membershipId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun freeze(call: RoutingCall, body: FreezeMembershipRequest) {
            db.transaction { freezeMembership(memberships, calendar, body.membershipId, body.startDate, body.endDate, body.reason) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun extend(call: RoutingCall, body: ExtendMembershipRequest) {
            db.transaction { extendMembership(memberships, calendar, body.membershipId, body.endDate, body.reason) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun unfreeze(call: RoutingCall, body: UnfreezeMembershipRequest) {
            db.transaction { unfreezeMembership(memberships, calendar, body.membershipId) }
        }
    }

/** Режим активации запроса с его датой; дата обязательна для режима «с даты». */
context(ctx: RequestContext)
private fun IssueMembershipRequest.activation(): Activation =
    when (activationMode) {
        ActivationMode.IMMEDIATE -> Activation.Immediate
        ActivationMode.ON_DATE ->
            Activation.OnDate(
                activateOn ?: throw CommonDomainError("ACTIVATION_DATE_REQUIRED", Messages.MembershipActivationDateRequired.localize()),
            )
        ActivationMode.ON_FIRST_VISIT -> Activation.OnFirstVisit(activationDeadline)
    }

/** Преобразует доменный абонемент в схему ответа со свойствами, выведенными на дату [today]. */
private fun Membership.toSchema(today: LocalDate, sale: MembershipSaleSchema): MembershipSchema =
    MembershipSchema(
        id = id,
        name = name,
        tariffPlanId = tariffPlanId,
        sessionsTotal = sessionsTotal,
        sessionsRemaining = sessionsRemaining,
        durationValue = duration.value,
        durationUnit = duration.unit,
        price = price,
        activationMode = activation.mode,
        activationDeadline = (activation as? Activation.OnFirstVisit)?.deadline,
        closeMode = closeMode,
        issuedOn = issuedOn,
        groups = groups.map { MembershipGroupSchema(it.id, it.name) },
        state = stateSchema(today),
        sale = sale,
    )

/** Состояние абонемента для ответа; для активного — свойства на дату [today]. */
private fun Membership.stateSchema(today: LocalDate): MembershipStateSchema =
    when (this) {
        is InactiveMembership -> MembershipStateSchemaInactive(activateOn = (activation as? Activation.OnDate)?.date)
        is ActiveMembership -> {
            val status = statusAt(today)
            MembershipStateSchemaActive(
                startDate = startDate,
                endDate = endDate,
                termPosition = status.termPosition,
                endingSoon = status.endingSoon.sorted(),
                closePending = status.closePending,
                freeze =
                    freezeAt(today)?.let {
                        MembershipFreezeSchema(it.start, it.end, it.reason, it.frozenBy, requireNotNull(it.statusAt(today)))
                    },
            )
        }
        is ClosedMembership -> MembershipStateSchemaClosed(startDate, endDate, closedOn, closeReason)
        is RevokedMembership -> MembershipStateSchemaRevoked(startDate, endDate)
    }
