//! Лицевой счёт клиента — аналог `DbClientLedgerView` и `DbClientPaymentOptionsView`: баланс, аванс, продажи с
//! долгом и (для истории) операции с балансом после каждой — оконная функция в том же SQL.

use api::generated::models::ClientLedgerResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use athletica_core::permissions::UserPermission;
use i18n::clients::CLIENT_NOT_FOUND;
use sqlx::PgConnection;

use super::{decode, money_json, require};

/// Баланс, аванс, долги и история операций клиента [client_id] от новых к старым (`DbClientLedgerView.byClient`).
/// Нужно право `CAN_VIEW_CLIENT_BALANCE`; нет клиента в организации — `CLIENT_NOT_FOUND`.
pub async fn client_ledger(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<ClientLedgerResponse, AppError> {
    require(ctx, UserPermission::CanViewClientBalance)?;
    ledger(ctx, conn, client_id, true).await
}

/// Баланс, аванс и продажи с долгом клиента [client_id] без истории — блок оплаты кассира
/// (`DbClientPaymentOptionsView.byClient`). Нужно право `CAN_ACCEPT_PAYMENTS`.
pub async fn client_payment_options(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<ClientLedgerResponse, AppError> {
    require(ctx, UserPermission::CanAcceptPayments)?;
    ledger(ctx, conn, client_id, false).await
}

/// Лицевой счёт клиента [client_id]; история операций — при [history] (`clientLedger`).
async fn ledger(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
    history: bool,
) -> Result<ClientLedgerResponse, AppError> {
    let response: Option<String> = sqlx::query_scalar(&ledger_sql())
        .bind(client_id)
        .bind(ctx.org_id)
        .bind(ctx.currency.code())
        .bind(history)
        .fetch_optional(conn)
        .await?;
    let response =
        athletica_core::ensure_some!(response, "CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang));
    decode("Лицевой счёт клиента", &response)
}

/// SQL лицевого счёта (`CLIENT_LEDGER_SQL`): `$1` — клиент, `$2` — организация, `$3` — валюта, `$4` — включать ли
/// историю.
fn ledger_sql() -> String {
    format!(
        "WITH entries AS (
    SELECT t.*, -SUM(p.amount) AS change,
           t.advance_used AS from_advance,
           EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id) AS reversed,
           e.name AS employee_name
    FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
    JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = a.org_id
    LEFT JOIN employees e ON e.id = t.created_by AND e.org_id = t.org_id
    WHERE a.org_id = $2 AND a.client_id = $1 AND a.kind IN ('advance', 'receivable')
    GROUP BY t.id, e.name
), history AS (
    SELECT *, SUM(change) OVER (ORDER BY occurred_on, created_at, id) AS balance_after FROM entries
), debts AS (
    SELECT s.id, s.sold_on, COALESCE(SUM(p.amount), 0) AS debt FROM sales s
    LEFT JOIN ledger_accounts a ON a.sale_id = s.id AND a.org_id = s.org_id AND a.kind = 'receivable'
    LEFT JOIN ledger_postings p ON p.account_id = a.id
    WHERE s.client_id = $1 AND s.org_id = $2 AND s.cancelled_at IS NULL
    GROUP BY s.id HAVING COALESCE(SUM(p.amount), 0) > 0
), summary AS (
    SELECT -COALESCE(SUM(p.amount) FILTER (WHERE a.kind = 'advance'), 0) AS advance,
            COALESCE(SUM(p.amount) FILTER (WHERE a.kind = 'receivable'), 0) AS debt
    FROM ledger_accounts a LEFT JOIN ledger_postings p ON p.account_id = a.id
    WHERE a.org_id = $2 AND a.client_id = $1
)
SELECT jsonb_build_object(
    'balance', {balance}, 'advance', {advance}, 'debt', {debt},
    'entries', COALESCE((SELECT jsonb_agg(jsonb_build_object(
        'id', id, 'kind', upper(kind), 'occurredOn', occurred_on, 'createdAt', created_at,
        'amount', {change}, 'balanceAfter', {balance_after},
        'fromAdvance', {from_advance}, 'performedBy', CASE WHEN employee_name IS NULL THEN NULL ELSE jsonb_build_object('id', created_by, 'name', employee_name) END,
        'comment', comment, 'saleId', sale_id, 'reversed', reversed
    ) ORDER BY occurred_on DESC, created_at DESC, id DESC) FROM history WHERE $4), '[]'),
    'salesWithDebt', COALESCE((SELECT jsonb_agg(jsonb_build_object('saleId', id, 'soldOn', sold_on, 'debt', {sale_debt}) ORDER BY sold_on, id) FROM debts), '[]')
)::text AS response FROM summary WHERE EXISTS (SELECT 1 FROM clients WHERE id = $1 AND org_id = $2)",
        balance = money_json("advance - debt"),
        advance = money_json("advance"),
        debt = money_json("debt"),
        change = money_json("change"),
        balance_after = money_json("balance_after"),
        from_advance = money_json("from_advance"),
        sale_debt = money_json("debt"),
    )
}
