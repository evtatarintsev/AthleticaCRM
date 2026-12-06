//! Карточка продажи — аналог `read/finance/DbSaleDetailView` и общих фрагментов SQL `read/finance/FinanceSql`.
//! Суммы оплат и возвратов вычисляются по главной книге; ответ собирает один SQL в JSON модели, как в Kotlin.

use api::generated::models::SaleDetailResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::SaleId;
use athletica_core::permissions::UserPermission;
use i18n::finance::SALE_NOT_FOUND;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Денежное выражение SQL [expression] как JSON-объект `Money` (`moneyJsonSql`); валюта — параметр `$3`. Все
/// поддерживаемые валюты имеют два разряда; выражения задаются только кодом проекции.
fn money_json(expression: &str) -> String {
    format!("jsonb_build_object('minorUnits', (({expression}) * 100)::bigint, 'currency', $3)")
}

/// Касса `c` доступна сотруднику организации (`CASH_ACCESS_SQL`): общая или филиала, к которому есть доступ, включая
/// владельца; [org] и [employee] — номера параметров запроса (`"$2"`), а не значения.
pub(crate) fn cash_access(org: &str, employee: &str) -> String {
    format!(
        "(c.branch_id IS NULL OR EXISTS (
    SELECT 1 FROM employees access_employee WHERE access_employee.id = {employee} AND access_employee.org_id = {org} AND
    (access_employee.is_owner OR access_employee.all_branches_access OR EXISTS (
        SELECT 1 FROM employee_branches eb WHERE eb.employee_id = access_employee.id AND eb.branch_id = c.branch_id
    ))
))"
    )
}

/// Возврат закрывает возможность исправить одну оплату `t` отдельно от продажи (`SALE_HAS_RETURN_SQL`).
const SALE_HAS_RETURN_SQL: &str = "EXISTS (
    SELECT 1 FROM ledger_transactions returned WHERE returned.sale_id = t.sale_id
    AND returned.org_id = t.org_id AND returned.kind = 'sale_return'
    AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = returned.id)
)";

/// Все кассы операции `t` доступны сотруднику (`TRANSACTION_CASH_ACCESS_SQL`).
fn transaction_cash_access() -> String {
    let access = cash_access("$2", "$4");
    format!(
        "NOT EXISTS (
    SELECT 1 FROM ledger_postings cash_p JOIN ledger_accounts cash_a ON cash_a.id = cash_p.account_id AND cash_a.kind = 'cash' AND cash_a.org_id = $2
    JOIN cash_accounts c ON c.id = cash_a.cash_account_id AND c.org_id = $2
    WHERE cash_p.transaction_id = t.id AND NOT {access}
)"
    )
}

/// SQL карточки: `$1` — продажа, `$2` — организация, `$3` — валюта, `$4` — сотрудник, `$5`/`$6` — права
/// `CAN_MANAGE_FINANCE`/`CAN_ACCEPT_PAYMENTS`, `$7` — «сегодня» организации.
fn detail_sql() -> String {
    let access = transaction_cash_access();
    let operation_amount = money_json(
        "COALESCE((SELECT SUM(abs(p.amount)) FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id \
         WHERE p.transaction_id = t.id AND ((t.kind = 'payment' AND a.kind = 'cash') OR (t.kind = 'sale_return' AND a.kind = 'revenue') \
         OR (t.kind = 'payout' AND a.kind = 'cash'))), 0) + CASE WHEN t.kind = 'payment' THEN t.advance_used ELSE 0 END",
    );
    format!(
        "WITH amounts AS (
    SELECT s.*, COALESCE((SELECT SUM(i.amount) FROM sale_items i WHERE i.sale_id = s.id), 0) AS total,
    COALESCE((SELECT -SUM(p.amount) FROM ledger_transactions t JOIN ledger_postings p ON p.transaction_id = t.id
        JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'receivable'
        WHERE t.sale_id = s.id AND t.org_id = s.org_id AND t.kind = 'payment'
        AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id)), 0) AS paid,
    COALESCE((SELECT SUM(p.amount) FROM ledger_transactions t JOIN ledger_postings p ON p.transaction_id = t.id
        JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'revenue'
        WHERE t.sale_id = s.id AND t.org_id = s.org_id AND t.kind = 'sale_return'
        AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id)), 0) AS returned,
    GREATEST(COALESCE((SELECT SUM(p.amount) FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
        WHERE a.sale_id = s.id AND a.org_id = s.org_id AND a.kind = 'receivable'), 0), 0) AS debt
    FROM sales s WHERE s.id = $1 AND s.org_id = $2
)
SELECT jsonb_build_object(
    'id', s.id, 'clientId', s.client_id, 'soldOn', s.sold_on,
    'performedBy', CASE WHEN e.id IS NULL THEN NULL ELSE jsonb_build_object('id', e.id, 'name', e.name) END,
    'total', {total}, 'paid', {paid}, 'returned', {returned}, 'debt', {debt},
    'paymentState', CASE WHEN s.debt = 0 THEN 'PAID' WHEN s.paid = 0 THEN 'UNPAID' ELSE 'PARTIAL' END,
    'cancelledAt', s.cancelled_at, 'cancelReason', s.cancel_reason,
    'items', (SELECT jsonb_agg(jsonb_build_object('id', i.id, 'kind', upper(i.kind), 'name', i.name, 'quantity', i.quantity,
        'unitPrice', {unit_price}, 'amount', {item_amount}) ORDER BY i.id) FROM sale_items i WHERE i.sale_id = s.id),
    'operations', COALESCE((SELECT jsonb_agg(jsonb_build_object(
        'id', t.id, 'kind', upper(t.kind), 'occurredOn', t.occurred_on,
        'amount', {operation_amount},
        'cash', COALESCE((SELECT jsonb_agg(jsonb_build_object('cashAccountId', a.cash_account_id, 'cashAccountName', c.name, 'amount', {cash_amount})) FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'cash' JOIN cash_accounts c ON c.id = a.cash_account_id AND c.org_id = s.org_id WHERE p.transaction_id = t.id), '[]'),
        'fromAdvance', {from_advance},
        'performedBy', CASE WHEN actor.id IS NULL THEN NULL ELSE jsonb_build_object('id', actor.id, 'name', actor.name) END,
        'comment', t.comment, 'reversed', EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id),
        'canReverse', {access} AND (t.kind <> 'payment' OR NOT {SALE_HAS_RETURN_SQL}) AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id) AND (
            ($5 AND t.kind IN ('payment', 'payout')) OR
            ($6 AND t.kind = 'payment' AND t.created_by = $4 AND (t.created_at AT TIME ZONE (SELECT timezone FROM organizations WHERE id = $2))::date = $7)
        )
    ) ORDER BY t.occurred_on DESC, t.created_at DESC, t.id DESC)
    FROM ledger_transactions t LEFT JOIN employees actor ON actor.id = t.created_by AND actor.org_id = t.org_id
    WHERE t.sale_id = s.id AND t.org_id = s.org_id AND t.kind IN ('payment', 'sale_return', 'payout') AND {access}), '[]')
)::text FROM amounts s LEFT JOIN employees e ON e.id = s.created_by AND e.org_id = s.org_id",
        total = money_json("s.total"),
        paid = money_json("s.paid"),
        returned = money_json("s.returned"),
        debt = money_json("s.debt"),
        unit_price = money_json("i.unit_price"),
        item_amount = money_json("i.amount"),
        cash_amount = money_json("abs(p.amount)"),
        from_advance = money_json("t.advance_used"),
    )
}

/// Документ продажи [sale_id] организации с вычисленными суммами и историей оплат, возвратов и выплат
/// (`DbSaleDetailView.byId`); операции с кассами недоступных филиалов скрыты. Кассир может отменить свою оплату,
/// записанную в день [today] организации. Нет продажи — `SALE_NOT_FOUND`.
pub async fn detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    sale_id: SaleId,
    today: Date,
) -> Result<SaleDetailResponse, AppError> {
    let response: Option<String> = sqlx::query_scalar(&detail_sql())
        .bind(sale_id)
        .bind(ctx.org_id)
        .bind(ctx.currency.code())
        .bind(ctx.employee.id)
        .bind(ctx.has_permission(UserPermission::CanManageFinance))
        .bind(ctx.has_permission(UserPermission::CanAcceptPayments))
        .bind(today.to_sqlx())
        .fetch_optional(conn)
        .await?;
    let response =
        athletica_core::ensure_some!(response, "SALE_NOT_FOUND", SALE_NOT_FOUND.get(ctx.lang));
    serde_json::from_str(&response)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("Карточка продажи: {err}")))
}
