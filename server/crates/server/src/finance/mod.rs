//! Раздел 5 «Финансы» — реализация `FinanceApi` (аналог `financeApi` в `routes/FinanceRoutes.kt`).
//!
//! Команды — доменные операции 9.1: пополнение аванса и оплата — `domain::client_payments::pay`, выплата, сторно
//! оплат и корректировка — `client_payments`, приход, расход, перевод и их сторно — `domain::cash_operations`.
//! Книга — на момент `Clock`. Чтение — `read::finance`: лицевой счёт, журнал (с «сегодня» организации), ДДС;
//! нормализация запросов (период, страница) и выгрузки CSV/XLSX — здесь, как в Kotlin.

use std::sync::Arc;

use api::generated::finance::{FinanceApi, finance_routes};
use api::generated::models::{
    AdjustAdvanceRequest, CashFlowReportRequest, CashFlowReportResponse, CashJournalRequest,
    CashJournalResponse, CashOperationRequest, ClientLedgerRequest, ClientLedgerResponse,
    PayoutAdvanceRequest, ReverseTransactionRequest, TopUpAdvanceRequest, TransferCashRequest,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::CashDirection;
use athletica_core::errors::AppError;
use axum::Router;
use domain::cash_operations::{self, CashOperation, Transfer};
use domain::client_payments;
use domain::ledger::Ledger;
use i18n::finance::FINANCE_PERIOD_INVALID;
use jiff::civil::Date;
use read::finance::cash_flow::CashFlowReportQuery;
use read::finance::journal::CashJournalQuery;

use crate::export::{ExportCell, ExportTable, export_file, text_cell};
use crate::state::AppState;

/// Маршруты финансов над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    finance_routes(state.clone(), state.clone())
}

impl FinanceApi for AppState {
    async fn advance_adjust(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AdjustAdvanceRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let client = domain::clients::active_by_id(&ctx, &mut tx, body.client_id).await?;
        client_payments::adjust(
            &ctx,
            &mut tx,
            &client,
            body.amount,
            &body.comment,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn advance_payout(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: PayoutAdvanceRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        client_payments::payout(
            &ctx,
            &mut tx,
            &ledger,
            body.client_id,
            body.cash_account_id,
            body.amount,
            body.occurred_on.0,
            body.comment,
            None,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn advance_top_up(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TopUpAdvanceRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        client_payments::pay(
            &ctx,
            &mut tx,
            &ledger,
            None,
            body.client_id,
            &crate::sales::payment(body.payment),
            body.occurred_on.0,
            body.comment,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn cash_flow(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CashFlowReportRequest,
    ) -> Result<CashFlowReportResponse, AppError> {
        self.cash_flow_report(&ctx, body).await
    }

    async fn cash_flow_export(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        body: CashFlowReportRequest,
    ) -> Result<Vec<u8>, AppError> {
        let report = self.cash_flow_report(&ctx, body).await?;
        export_file(call, "cash-flow", &cash_flow_table(report))
    }

    async fn client_ledger(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientLedgerRequest,
    ) -> Result<ClientLedgerResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::finance::ledger::client_ledger(&ctx, &mut conn, body.client_id).await
    }

    async fn client_payment_options(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientLedgerRequest,
    ) -> Result<ClientLedgerResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::finance::ledger::client_payment_options(&ctx, &mut conn, body.client_id).await
    }

    async fn expense(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CashOperationRequest,
    ) -> Result<(), AppError> {
        self.record(&ctx, body, CashDirection::Expense).await
    }

    async fn income(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CashOperationRequest,
    ) -> Result<(), AppError> {
        self.record(&ctx, body, CashDirection::Income).await
    }

    async fn journal(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CashJournalRequest,
    ) -> Result<CashJournalResponse, AppError> {
        let (limit, offset) = (body.limit.clamp(1, 100), body.offset.max(0));
        self.journal_page(&ctx, body, limit, offset).await
    }

    async fn journal_export(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        body: CashJournalRequest,
    ) -> Result<Vec<u8>, AppError> {
        let journal = self.journal_page(&ctx, body, i32::MAX, 0).await?;
        export_file(call, "cash-journal", &journal_table(journal))
    }

    async fn operations_reverse(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ReverseTransactionRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        cash_operations::reverse(&ctx, &mut tx, &ledger, body.transaction_id, &body.reason).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn payments_reverse(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ReverseTransactionRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        client_payments::reverse(&ctx, &mut tx, &ledger, body.transaction_id, &body.reason).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn transfer(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TransferCashRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        let transfer = Transfer {
            from_cash_account_id: body.from_cash_account_id,
            to_cash_account_id: body.to_cash_account_id,
            amount: body.amount,
            occurred_on: body.occurred_on.0,
            comment: body.comment,
        };
        cash_operations::transfer(&ctx, &mut tx, &ledger, transfer).await?;
        tx.commit().await?;
        Ok(())
    }
}

impl AppState {
    /// Приход или расход [direction] по запросу [body] (`CashOperations.record`).
    async fn record(
        &self,
        ctx: &EmployeeCtx,
        body: CashOperationRequest,
        direction: CashDirection,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        let operation = CashOperation {
            cash_account_id: body.cash_account_id,
            article_id: body.article_id,
            amount: body.amount,
            occurred_on: body.occurred_on.0,
            counterparty_employee_id: body.counterparty_employee_id,
            counterparty_text: body.counterparty_text,
            comment: body.comment,
        };
        cash_operations::record(ctx, &mut tx, &ledger, operation, direction).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Страница журнала [body] с размером [limit] и смещением [offset]; «сегодня» — организации на момент `Clock`.
    async fn journal_page(
        &self,
        ctx: &EmployeeCtx,
        body: CashJournalRequest,
        limit: i32,
        offset: i32,
    ) -> Result<CashJournalResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let today = domain::org::today(ctx, &mut conn, self.clock.now()).await?;
        ensure_period(ctx, body.from.0, body.to.0)?;
        let query = CashJournalQuery {
            from: body.from.0,
            to: body.to.0,
            cash_account_ids: body.cash_account_ids,
            article_ids: body.article_ids,
            kinds: body.kinds,
            client_id: body.client_id,
            employee_id: body.employee_id,
            include_reversed: body.include_reversed,
            limit,
            offset,
            today,
        };
        read::finance::journal::page(ctx, &mut conn, &query).await
    }

    /// ДДС по запросу [body].
    async fn cash_flow_report(
        &self,
        ctx: &EmployeeCtx,
        body: CashFlowReportRequest,
    ) -> Result<CashFlowReportResponse, AppError> {
        ensure_period(ctx, body.from.0, body.to.0)?;
        let query = CashFlowReportQuery {
            from: body.from.0,
            to: body.to.0,
            cash_account_ids: body.cash_account_ids,
        };
        let mut conn = self.db.acquire().await?;
        read::finance::cash_flow::report(ctx, &mut conn, &query).await
    }
}

/// Период [from]..[to] не перевёрнут, иначе `FINANCE_PERIOD_INVALID` (`ensurePeriod`).
fn ensure_period(ctx: &EmployeeCtx, from: Date, to: Date) -> Result<(), AppError> {
    athletica_core::ensure!(
        from <= to,
        "FINANCE_PERIOD_INVALID",
        FINANCE_PERIOD_INVALID.get(ctx.lang)
    );
    Ok(())
}

/// Имя варианта перечисления [value] в JSON (`Enum.name` Kotlin: `PAYMENT`).
fn enum_name<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|it| it.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Таблица выгрузки журнала [journal] — колонки `journalExport`.
fn journal_table(journal: CashJournalResponse) -> ExportTable {
    let headers = [
        "Date",
        "Kind",
        "Cash account",
        "Article",
        "Amount",
        "Client",
        "Sale",
        "Counterparty",
        "Comment",
        "Author",
        "Reversed",
        "Reversal reason",
        "Reversed by",
    ];
    ExportTable {
        headers: headers.map(String::from).to_vec(),
        rows: journal
            .entries
            .into_iter()
            .map(|it| {
                let cash = std::iter::once(it.cash_account_name)
                    .chain(it.counter_cash_account_name)
                    .collect::<Vec<_>>()
                    .join(" / ");
                vec![
                    ExportCell::Day(it.occurred_on.0),
                    ExportCell::Text(enum_name(it.kind)),
                    text_cell(Some(cash)),
                    text_cell(it.article_name),
                    ExportCell::Amount(it.amount),
                    text_cell(it.client_name),
                    text_cell(it.sale_id.map(|id| id.to_string())),
                    text_cell(it.counterparty),
                    text_cell(it.comment),
                    text_cell(it.performed_by.map(|by| by.name)),
                    ExportCell::Text(it.reversed.to_string()),
                    text_cell(it.reversal_reason),
                    text_cell(it.reversed_by.map(|by| by.name)),
                ]
            })
            .collect(),
    }
}

/// Таблица выгрузки ДДС [report] — колонки `cashFlowExport`: статья, группа, месяцы, итог; затем остатки.
fn cash_flow_table(report: CashFlowReportResponse) -> ExportTable {
    let no_months = || report.months.iter().map(|_| ExportCell::Empty);
    let balance = |name: &str, amount| {
        [ExportCell::Text(name.into()), ExportCell::Empty]
            .into_iter()
            .chain(no_months())
            .chain([ExportCell::Amount(amount)])
            .collect()
    };
    let mut rows: Vec<Vec<ExportCell>> = report
        .rows
        .iter()
        .map(|it| {
            [
                ExportCell::Text(it.name.clone()),
                text_cell(it.parent_name.clone()),
            ]
            .into_iter()
            .chain(it.amounts.iter().map(|amount| ExportCell::Amount(*amount)))
            .chain([ExportCell::Amount(it.total)])
            .collect()
        })
        .collect();
    rows.push(balance("Opening", report.opening));
    rows.push(balance("Closing", report.closing));
    let headers = ["Article".to_owned(), "Group".to_owned()]
        .into_iter()
        .chain(report.months.iter().cloned())
        .chain(["Total".to_owned()])
        .collect();
    ExportTable { headers, rows }
}

#[cfg(test)]
mod tests;
