//! ДДС — аналог `DbCashFlowReportView`: помесячное движение по статьям по датам проводок (сторно не переписывает
//! прошлые месяцы), группы статей, переводы и ввод остатков отдельными строками, остатки на начало и конец.

use api::generated::models::CashFlowReportResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::CashAccountId;
use athletica_core::permissions::UserPermission;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{cash_access, decode, money_json, require};

/// Нормализованный запрос ДДС (`CashFlowReportQuery`): период проверен в `server`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashFlowReportQuery {
    /// Первая дата периода.
    pub from: Date,
    /// Последняя дата периода, не раньше [`Self::from`].
    pub to: Date,
    /// Отбор по кассам; пустой — все доступные.
    pub cash_account_ids: Vec<CashAccountId>,
}

/// Помесячный ДДС по статьям за период [query] с остатками на начало и конец (`DbCashFlowReportView.report`).
/// Нужно право `CAN_VIEW_FINANCE`.
pub async fn report(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &CashFlowReportQuery,
) -> Result<CashFlowReportResponse, AppError> {
    require(ctx, UserPermission::CanViewFinance)?;
    let cash_ids: Vec<Uuid> = query.cash_account_ids.iter().map(|it| it.0).collect();
    let response: String = sqlx::query_scalar(&report_sql())
        .bind(query.from.to_sqlx())
        .bind(ctx.org_id)
        .bind(ctx.currency.code())
        .bind(ctx.employee.id)
        .bind(query.to.to_sqlx())
        .bind(&cash_ids)
        .fetch_one(conn)
        .await?;
    decode("ДДС", &response)
}

/// SQL ДДС: `$1`/`$5` — период, `$2` — организация, `$3` — валюта, `$4` — сотрудник, `$6` — кассы (пустой массив —
/// все доступные).
fn report_sql() -> String {
    let cash_access_sql = cash_access("$2", "$4");
    format!(
        "WITH cash AS (
    SELECT c.id FROM cash_accounts c WHERE c.org_id = $2
    AND (cardinality($6::uuid[]) = 0 OR c.id = ANY($6)) AND {cash_access_sql}
), postings AS (
    SELECT p.amount, p.article_id, t.occurred_on, COALESCE(original.kind, t.kind) AS kind
    FROM cash c JOIN ledger_accounts a ON a.cash_account_id = c.id AND a.org_id = $2 AND a.kind = 'cash'
    JOIN ledger_postings p ON p.account_id = a.id JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = $2
    LEFT JOIN ledger_transactions original ON original.id = t.reverses_id AND original.org_id = t.org_id
    WHERE t.occurred_on <= $5
), months AS (
    SELECT generate_series(date_trunc('month', $1::date), date_trunc('month', $5::date), interval '1 month')::date AS month
), movement AS (
    SELECT date_trunc('month', p.occurred_on)::date AS month, p.article_id,
        CASE WHEN p.kind = 'opening' THEN 'opening' WHEN p.kind = 'transfer' THEN 'transfer' ELSE 'article' END AS row_kind,
        SUM(p.amount) AS amount
    FROM postings p WHERE p.occurred_on >= $1 GROUP BY 1, 2, 3
), grouped_movement AS (
    SELECT * FROM movement
    UNION ALL
    SELECT v.month, a.parent_id AS article_id, 'group' AS row_kind, SUM(v.amount) AS amount
    FROM movement v JOIN cash_articles a ON a.id = v.article_id AND a.org_id = $2
    WHERE a.parent_id IS NOT NULL GROUP BY v.month, a.parent_id
), row_keys AS (SELECT DISTINCT article_id, row_kind FROM grouped_movement), rows AS (
    SELECT k.article_id, k.row_kind, a.name, a.direction, a.parent_id, parent.name AS parent_name,
        jsonb_agg({month_amount} ORDER BY m.month) AS amounts,
        SUM(CASE WHEN a.direction = 'expense' THEN -COALESCE(v.amount, 0) ELSE COALESCE(v.amount, 0) END) AS total
    FROM row_keys k CROSS JOIN months m
    LEFT JOIN grouped_movement v ON v.month = m.month AND v.article_id IS NOT DISTINCT FROM k.article_id AND v.row_kind = k.row_kind
    LEFT JOIN cash_articles a ON a.id = k.article_id AND a.org_id = $2
    LEFT JOIN cash_articles parent ON parent.id = a.parent_id AND parent.org_id = $2
    GROUP BY k.article_id, k.row_kind, a.name, a.direction, a.parent_id, parent.name HAVING bool_or(COALESCE(v.amount, 0) <> 0)
), totals AS (
    SELECT COALESCE(SUM(amount) FILTER (WHERE occurred_on < $1), 0) AS opening,
        COALESCE(SUM(amount), 0) AS closing FROM postings
)
SELECT jsonb_build_object(
    'months', (SELECT jsonb_agg(to_char(month, 'YYYY-MM') ORDER BY month) FROM months),
    'rows', COALESCE((SELECT jsonb_agg(jsonb_build_object(
        'articleId', article_id, 'name', COALESCE(name, row_kind), 'parentId', parent_id, 'parentName', parent_name,
        'direction', upper(direction), 'kind', row_kind, 'amounts', amounts, 'total', {total}
    ) ORDER BY direction NULLS FIRST, COALESCE(parent_name, name, row_kind), (row_kind = 'group') DESC, name) FROM rows), '[]'),
    'opening', {opening}, 'closing', {closing},
    'receipts', {receipts},
    'expenses', {expenses}
)::text AS response FROM totals",
        month_amount = money_json(
            "CASE WHEN a.direction = 'expense' THEN -COALESCE(v.amount, 0) ELSE COALESCE(v.amount, 0) END"
        ),
        total = money_json("total"),
        opening = money_json("opening"),
        closing = money_json("closing"),
        receipts = money_json(
            "COALESCE((SELECT SUM(total) FROM rows WHERE direction = 'income' AND row_kind <> 'group'), 0)"
        ),
        expenses = money_json(
            "COALESCE((SELECT SUM(total) FROM rows WHERE direction = 'expense' AND row_kind <> 'group'), 0)"
        ),
    )
}
