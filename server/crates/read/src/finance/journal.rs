//! Кассовый журнал — аналог `DbCashJournalView`: исходная операция одной строкой с признаком отмены (строки сторно
//! нет), итоги прихода и расхода без отменённых операций и переводов; кассы — только доступные сотруднику.

use api::generated::models::CashJournalResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::LedgerKind;
use athletica_core::errors::AppError;
use athletica_core::ids::{CashAccountId, CashArticleId, ClientId, EmployeeId};
use athletica_core::permissions::UserPermission;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    SALE_HAS_RETURN_SQL, cash_access, created_today, decode, money_json, require,
    transaction_cash_access,
};

/// Нормализованный запрос журнала (`CashJournalQuery`): период проверен, лимит и смещение ограничены в `server`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashJournalQuery {
    /// Первая дата операции периода.
    pub from: Date,
    /// Последняя дата операции периода, не раньше [`Self::from`].
    pub to: Date,
    /// Отбор по кассам; пустой — все доступные.
    pub cash_account_ids: Vec<CashAccountId>,
    /// Отбор по статьям; пустой — все.
    pub article_ids: Vec<CashArticleId>,
    /// Отбор по видам операций; пустой — все.
    pub kinds: Vec<LedgerKind>,
    /// Отбор по клиенту.
    pub client_id: Option<ClientId>,
    /// Отбор по автору операции.
    pub employee_id: Option<EmployeeId>,
    /// Показывать ли отменённые операции.
    pub include_reversed: bool,
    /// Размер страницы.
    pub limit: i32,
    /// Смещение страницы.
    pub offset: i32,
    /// «Сегодня» организации: кассир может отменить только свою сегодняшнюю оплату.
    pub today: Date,
}

/// Страница журнала по фильтрам [query] с общим количеством и итогами (`DbCashJournalView.page`). Нужно право
/// `CAN_VIEW_FINANCE`.
pub async fn page(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &CashJournalQuery,
) -> Result<CashJournalResponse, AppError> {
    require(ctx, UserPermission::CanViewFinance)?;
    let cash_ids: Vec<Uuid> = query.cash_account_ids.iter().map(|it| it.0).collect();
    let article_ids: Vec<Uuid> = query.article_ids.iter().map(|it| it.0).collect();
    let kinds: Vec<String> = query.kinds.iter().map(|it| kind_code(*it)).collect();
    let response: String = sqlx::query_scalar(&page_sql())
        .bind(query.today.to_sqlx())
        .bind(ctx.org_id)
        .bind(ctx.currency.code())
        .bind(ctx.employee.id)
        .bind(query.from.to_sqlx())
        .bind(query.to.to_sqlx())
        .bind(&cash_ids)
        .bind(&article_ids)
        .bind(&kinds)
        .bind(query.client_id)
        .bind(query.employee_id)
        .bind(ctx.has_permission(UserPermission::CanManageFinance))
        .bind(ctx.has_permission(UserPermission::CanAcceptPayments))
        .bind(query.include_reversed)
        .bind(query.limit)
        .bind(query.offset)
        .fetch_one(conn)
        .await?;
    decode("Кассовый журнал", &response)
}

/// Значение `ledger_transactions.kind` вида [kind] — имя варианта в нижнем регистре (`name.lowercase()`).
fn kind_code(kind: LedgerKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|it| it.as_str().map(str::to_lowercase))
        .unwrap_or_default()
}

/// SQL журнала: `$1` — «сегодня», `$2` — организация, `$3` — валюта, `$4` — сотрудник, `$5`/`$6` — период,
/// `$7`/`$8`/`$9` — кассы, статьи, виды (пустой массив — без отбора), `$10` — клиент, `$11` — автор, `$12`/`$13` —
/// права `CAN_MANAGE_FINANCE`/`CAN_ACCEPT_PAYMENTS`, `$14` — показывать отменённые, `$15`/`$16` — страница.
fn page_sql() -> String {
    let cash_access_sql = cash_access("$2", "$4");
    format!(
        "WITH visible_cash AS (SELECT c.* FROM cash_accounts c WHERE c.org_id = $2 AND {cash_access_sql}), raw AS (
    SELECT t.id, t.org_id, t.kind, t.occurred_on, t.created_at, t.sale_id, t.comment, t.created_by,
        c.id AS cash_id, c.name AS cash_name, p.id AS posting_id, p.amount, p.article_id, article.name AS article_name,
        COALESCE(s.client_id, (SELECT a2.client_id FROM ledger_postings p2 JOIN ledger_accounts a2 ON a2.id = p2.account_id
            WHERE p2.transaction_id = t.id AND a2.org_id = $2 AND a2.client_id IS NOT NULL LIMIT 1)) AS client_id,
        COALESCE(t.counterparty_text, counterparty.name) AS counterparty,
        e.name AS actor_name, r.id AS reversal_id, r.comment AS reversal_reason, r.created_by AS reversal_actor, re.name AS reversal_actor_name,
        row_number() OVER (PARTITION BY t.id ORDER BY p.amount DESC, p.id) AS cash_rank
    FROM visible_cash c JOIN ledger_accounts a ON a.cash_account_id = c.id AND a.org_id = $2 AND a.kind = 'cash'
    JOIN ledger_postings p ON p.account_id = a.id JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = $2
    LEFT JOIN cash_articles article ON article.id = p.article_id AND article.org_id = $2
    LEFT JOIN sales s ON s.id = t.sale_id AND s.org_id = $2
    LEFT JOIN employees e ON e.id = t.created_by AND e.org_id = $2
    LEFT JOIN employees counterparty ON counterparty.id = t.counterparty_employee_id AND counterparty.org_id = $2
    LEFT JOIN ledger_transactions r ON r.reverses_id = t.id AND r.org_id = $2
    LEFT JOIN employees re ON re.id = r.created_by AND re.org_id = $2
    WHERE t.kind <> 'reversal' AND t.occurred_on BETWEEN $5 AND $6
    AND (cardinality($7::uuid[]) = 0 OR c.id = ANY($7)) AND (cardinality($8::uuid[]) = 0 OR p.article_id = ANY($8))
    AND (cardinality($9::text[]) = 0 OR t.kind = ANY($9)) AND ($11::uuid IS NULL OR t.created_by = $11)
    AND ($14 OR r.id IS NULL)
), filtered AS (
    SELECT raw.*, client.name AS client_name FROM raw LEFT JOIN clients client ON client.id = raw.client_id AND client.org_id = $2
    WHERE (kind <> 'transfer' OR cash_rank = 1) AND ($10::uuid IS NULL OR raw.client_id = $10)
), page AS (
    SELECT t.*, counter.id AS counter_cash_id, counter.name AS counter_cash_name,
        {cash_accessible} AS cash_accessible, {SALE_HAS_RETURN_SQL} AS sale_has_return
    FROM (SELECT * FROM filtered ORDER BY occurred_on DESC, created_at DESC, id DESC, posting_id LIMIT $15 OFFSET $16) t
    LEFT JOIN LATERAL (SELECT c2.id, c2.name FROM ledger_postings p2 JOIN ledger_accounts a2 ON a2.id = p2.account_id AND a2.kind = 'cash'
        JOIN visible_cash c2 ON c2.id = a2.cash_account_id WHERE p2.transaction_id = t.id AND c2.id <> t.cash_id LIMIT 1) counter ON true
)
SELECT jsonb_build_object(
    'count', (SELECT COUNT(*) FROM filtered),
    'receipts', {receipts},
    'expenses', {expenses},
    'entries', COALESCE((SELECT jsonb_agg(jsonb_build_object(
        'id', id, 'kind', upper(kind), 'occurredOn', occurred_on, 'cashAccountId', cash_id, 'cashAccountName', cash_name,
        'counterCashAccountId', counter_cash_id, 'counterCashAccountName', counter_cash_name,
        'articleId', article_id, 'articleName', article_name, 'amount', {amount},
        'clientId', client_id, 'clientName', client_name, 'saleId', sale_id, 'counterparty', counterparty, 'comment', comment,
        'performedBy', CASE WHEN actor_name IS NULL THEN NULL ELSE jsonb_build_object('id', created_by, 'name', actor_name) END,
        'reversed', reversal_id IS NOT NULL, 'reversalReason', reversal_reason,
        'canReverse', cash_accessible AND (kind <> 'payment' OR NOT sale_has_return) AND reversal_id IS NULL AND (($12 AND kind IN ('income', 'expense', 'transfer', 'payment', 'payout')) OR
            ($13 AND kind = 'payment' AND created_by = $4 AND {created_today})),
        'reversedBy', CASE WHEN reversal_actor_name IS NULL THEN NULL ELSE jsonb_build_object('id', reversal_actor, 'name', reversal_actor_name) END
    ) ORDER BY occurred_on DESC, created_at DESC, id DESC, posting_id) FROM page), '[]')
)::text AS response",
        cash_accessible = transaction_cash_access(),
        receipts = money_json(
            "COALESCE((SELECT SUM(amount) FROM filtered WHERE amount > 0 AND reversal_id IS NULL AND kind NOT IN ('transfer', 'opening')), 0)"
        ),
        expenses = money_json(
            "COALESCE((SELECT -SUM(amount) FROM filtered WHERE amount < 0 AND reversal_id IS NULL AND kind NOT IN ('transfer', 'opening')), 0)"
        ),
        amount = money_json("amount"),
        created_today = created_today("page", "$1"),
    )
}
