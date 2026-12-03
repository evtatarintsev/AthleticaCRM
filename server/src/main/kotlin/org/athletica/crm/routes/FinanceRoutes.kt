package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.exportFormat
import org.athletica.crm.api.generated.CashAccountsApi
import org.athletica.crm.api.generated.CashArticlesApi
import org.athletica.crm.api.generated.FinanceApi
import org.athletica.crm.api.generated.SalesApi
import org.athletica.crm.api.generated.models.AdjustAdvanceRequest
import org.athletica.crm.api.generated.models.ArchiveCashAccountRequest
import org.athletica.crm.api.generated.models.ArchiveCashArticleRequest
import org.athletica.crm.api.generated.models.CancelSaleRequest
import org.athletica.crm.api.generated.models.CashAccountBalancesResponse
import org.athletica.crm.api.generated.models.CashArticlesResponse
import org.athletica.crm.api.generated.models.CashFlowReportRequest
import org.athletica.crm.api.generated.models.CashFlowReportResponse
import org.athletica.crm.api.generated.models.CashJournalRequest
import org.athletica.crm.api.generated.models.CashJournalResponse
import org.athletica.crm.api.generated.models.CashOperationRequest
import org.athletica.crm.api.generated.models.ClientLedgerRequest
import org.athletica.crm.api.generated.models.ClientLedgerResponse
import org.athletica.crm.api.generated.models.CreateSaleRequest
import org.athletica.crm.api.generated.models.PaySaleRequest
import org.athletica.crm.api.generated.models.PayoutAdvanceRequest
import org.athletica.crm.api.generated.models.ReturnSaleRequest
import org.athletica.crm.api.generated.models.ReverseTransactionRequest
import org.athletica.crm.api.generated.models.SaleDetailResponse
import org.athletica.crm.api.generated.models.SaleRequest
import org.athletica.crm.api.generated.models.SaveCashAccountRequest
import org.athletica.crm.api.generated.models.SaveCashArticleRequest
import org.athletica.crm.api.generated.models.TopUpAdvanceRequest
import org.athletica.crm.api.generated.models.TransferCashRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.finance.CashDirection
import org.athletica.crm.domain.cashaccounts.CashAccounts
import org.athletica.crm.domain.casharticles.CashArticles
import org.athletica.crm.domain.clients.Clients
import org.athletica.crm.domain.clients.activeById
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.domain.sales.Sales
import org.athletica.crm.i18n.LocalizationKey
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.finance.CashFlowReportQuery
import org.athletica.crm.read.finance.CashJournalQuery
import org.athletica.crm.read.finance.SaleDetailQuery
import org.athletica.crm.routes.export.ExportCell
import org.athletica.crm.routes.export.ExportTable
import org.athletica.crm.routes.export.exportFile
import org.athletica.crm.routes.export.textCell
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.finance.CashOperations
import org.athletica.crm.usecases.finance.ClientPayments
import org.athletica.crm.usecases.finance.SaleActions

/** Реализация [CashAccountsApi]: кассы и счета организации с остатками. */
context(db: Database)
fun cashAccountsApi(
    accounts: CashAccounts,
    views: ReadViews,
): CashAccountsApi =
    object : CashAccountsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): CashAccountBalancesResponse = db.transaction { views.cashAccountBalances.all() }

        context(ctx: EmployeeRequestContext)
        override suspend fun save(call: RoutingCall, body: SaveCashAccountRequest) {
            db.transaction { accounts.save(body.id, body.name, body.kind, body.branchId, body.openingBalance, body.openingOn) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun archive(call: RoutingCall, body: ArchiveCashAccountRequest) {
            db.transaction { accounts.archive(body.id, body.archived) }
        }
    }

/** Реализация [CashArticlesApi]: статьи движения денег. */
context(db: Database)
fun cashArticlesApi(
    articles: CashArticles,
    views: ReadViews,
): CashArticlesApi =
    object : CashArticlesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): CashArticlesResponse = db.transaction { views.cashArticles.all() }

        context(ctx: EmployeeRequestContext)
        override suspend fun save(call: RoutingCall, body: SaveCashArticleRequest) {
            db.transaction { articles.save(body.id, body.name, body.direction, body.parentId, body.isGroup) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun archive(call: RoutingCall, body: ArchiveCashArticleRequest) {
            db.transaction { articles.archive(body.id, body.archived) }
        }
    }

/**
 * Реализация [FinanceApi]: финансовые команды и проекции. Нормализация запросов журнала и ДДС
 * (период, страница, «сегодня» организации из [calendar]) — здесь.
 */
context(db: Database)
fun financeApi(
    payments: ClientPayments,
    operations: CashOperations,
    clients: Clients,
    calendar: OrgCalendar,
    views: ReadViews,
): FinanceApi =
    object : FinanceApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun clientLedger(call: RoutingCall, body: ClientLedgerRequest): ClientLedgerResponse = db.transaction { views.clientLedger.byClient(body.clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun clientPaymentOptions(call: RoutingCall, body: ClientLedgerRequest): ClientLedgerResponse = db.transaction { views.clientPaymentOptions.byClient(body.clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun advanceTopUp(call: RoutingCall, body: TopUpAdvanceRequest) {
            db.transaction { payments.pay(null, body.clientId, body.payment, body.occurredOn, body.comment) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun advancePayout(call: RoutingCall, body: PayoutAdvanceRequest) {
            db.transaction { payments.payout(body.clientId, body.cashAccountId, body.amount, body.occurredOn, body.comment) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun advanceAdjust(call: RoutingCall, body: AdjustAdvanceRequest) {
            db.transaction { payments.adjust(clients.activeById(body.clientId), body.amount, body.comment) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun paymentsReverse(call: RoutingCall, body: ReverseTransactionRequest) {
            db.transaction { payments.reverse(body.transactionId, body.reason) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun income(call: RoutingCall, body: CashOperationRequest) {
            db.transaction { operations.record(body, CashDirection.INCOME) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun expense(call: RoutingCall, body: CashOperationRequest) {
            db.transaction { operations.record(body, CashDirection.EXPENSE) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun transfer(call: RoutingCall, body: TransferCashRequest) {
            db.transaction { operations.transfer(body) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun operationsReverse(call: RoutingCall, body: ReverseTransactionRequest) {
            db.transaction { operations.reverse(body.transactionId, body.reason) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun journal(call: RoutingCall, body: CashJournalRequest): CashJournalResponse = db.transaction { views.cashJournal.page(body.toQuery(calendar.today(), body.limit.coerceIn(1, 100), body.offset.coerceAtLeast(0))) }

        context(ctx: EmployeeRequestContext)
        override suspend fun cashFlow(call: RoutingCall, body: CashFlowReportRequest): CashFlowReportResponse = db.transaction { views.cashFlowReport.report(body.toQuery()) }

        context(ctx: EmployeeRequestContext)
        override suspend fun journalExport(call: RoutingCall, body: CashJournalRequest): ByteArray {
            val result = db.transaction { views.cashJournal.page(body.toQuery(calendar.today(), Int.MAX_VALUE, 0)) }
            return call.exportFile(
                "cash-journal",
                exportFormat(call.request.queryParameters["format"]),
                ExportTable(
                    listOf("Date", "Kind", "Cash account", "Article", "Amount", "Client", "Sale", "Counterparty", "Comment", "Author", "Reversed", "Reversal reason", "Reversed by"),
                    result.entries.map {
                        listOf(
                            ExportCell.Day(it.occurredOn),
                            ExportCell.Text(it.kind.name),
                            textCell(listOfNotNull(it.cashAccountName, it.counterCashAccountName).joinToString(" / ")),
                            textCell(it.articleName),
                            ExportCell.Amount(it.amount),
                            textCell(it.clientName),
                            textCell(it.saleId?.toString()),
                            textCell(it.counterparty),
                            textCell(it.comment),
                            textCell(it.performedBy?.name),
                            ExportCell.Text(it.reversed.toString()),
                            textCell(it.reversalReason),
                            textCell(it.reversedBy?.name),
                        )
                    },
                ),
            )
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun cashFlowExport(call: RoutingCall, body: CashFlowReportRequest): ByteArray {
            val result = db.transaction { views.cashFlowReport.report(body.toQuery()) }
            val noMonths = result.months.map { ExportCell.Empty }
            return call.exportFile(
                "cash-flow",
                exportFormat(call.request.queryParameters["format"]),
                ExportTable(
                    listOf("Article", "Group") + result.months + "Total",
                    result.rows.map { listOf(ExportCell.Text(it.name), textCell(it.parentName)) + it.amounts.map(ExportCell::Amount) + ExportCell.Amount(it.total) } +
                        listOf(
                            listOf(ExportCell.Text("Opening"), ExportCell.Empty) + noMonths + ExportCell.Amount(result.opening),
                            listOf(ExportCell.Text("Closing"), ExportCell.Empty) + noMonths + ExportCell.Amount(result.closing),
                        ),
                ),
            )
        }
    }

/** Реализация [SalesApi]: продажи — создание, карточка, оплата, возврат и отмена. */
context(db: Database)
fun salesApi(
    payments: ClientPayments,
    saleActions: SaleActions,
    sales: Sales,
    calendar: OrgCalendar,
    views: ReadViews,
): SalesApi =
    object : SalesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateSaleRequest) {
            db.transaction { saleActions.create(body) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall, body: SaleRequest): SaleDetailResponse = db.transaction { views.saleDetail.byId(SaleDetailQuery(body.saleId, calendar.today())) }

        context(ctx: EmployeeRequestContext)
        override suspend fun pay(call: RoutingCall, body: PaySaleRequest) {
            db.transaction { payments.pay(body.saleId, sales.byId(body.saleId).clientId, body.payment, body.occurredOn, body.comment) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun `return`(call: RoutingCall, body: ReturnSaleRequest) {
            db.transaction { saleActions.returnSale(body.saleId, body.amount, body.reason, body.cashAccountId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun cancel(call: RoutingCall, body: CancelSaleRequest) {
            db.transaction { saleActions.cancel(body.saleId, body.reason) }
        }
    }

/** Нормализованный запрос журнала со страницей [limit]/[offset] и сегодняшней датой [today]. */
context(ctx: EmployeeRequestContext)
private fun CashJournalRequest.toQuery(today: LocalDate, limit: Int, offset: Int): CashJournalQuery {
    ensurePeriod(from, to)
    return CashJournalQuery(from, to, cashAccountIds, articleIds, kinds, clientId, employeeId, includeReversed, limit, offset, today)
}

/** Нормализованный запрос ДДС. */
context(ctx: EmployeeRequestContext)
private fun CashFlowReportRequest.toQuery(): CashFlowReportQuery {
    ensurePeriod(from, to)
    return CashFlowReportQuery(from, to, cashAccountIds)
}

/** Проверяет, что период [from]..[to] не перевёрнут. */
context(ctx: EmployeeRequestContext)
private fun ensurePeriod(from: LocalDate, to: LocalDate) {
    ensure(from <= to) { CommonDomainError("FINANCE_PERIOD_INVALID", FinancePeriodInvalid.localize()) }
}

private object FinancePeriodInvalid : LocalizationKey {
    override val ru = "Начало периода позже его конца"
    override val en = "The period start is after its end"
}
