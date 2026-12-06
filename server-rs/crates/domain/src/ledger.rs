//! Главная книга — пока только корректировка аванса клиента, которую делает импорт клиентов: аналог
//! `ClientPayments.adjust` с `Ledger.account`, `Ledger.lock`, `Ledger.record` и `LedgerEntries.adjustment`.
//! Остальные операции переводит раздел «Финансы».

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, LedgerAccountId, LedgerTransactionId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::kotlin_trim;
use i18n::clients::{FINANCE_ACCESS_DENIED, LEDGER_VALIDATION};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};
use crate::clients::ActiveClient;

/// Наибольшая сумма проводки в минорных единицах — 18 цифр `ledger_postings.amount` (`LedgerEntry.of`).
const MAX_POSTING_MINOR_UNITS: u64 = 999_999_999_999_999_999;

/// Корректирует аванс клиента [client] на [amount] против счёта корректировок датой операции [occurred_on]
/// (сегодня организации) с комментарием [note]; кассы не затрагивает. Нужно право `CAN_MANAGE_FINANCE`, клиент
/// в архиве — `CLIENT_ARCHIVED`, сумма шире `NUMERIC(18, 2)` — `FINANCE_AMOUNT_TOO_LARGE`. Момент записи — [now].
/// Пишет корректировку в журнал аудита.
// shortcut: проверки суммы и причины (`FINANCE_AMOUNT_INVALID`, `FINANCE_REASON_REQUIRED`) делает вызывающий
// (импорт передаёт ненулевую сумму в валюте организации и непустую причину); перенести сюда с разделом «Финансы».
pub async fn adjust(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client: &ActiveClient,
    amount: Money,
    note: &str,
    occurred_on: Date,
    now: Timestamp,
) -> Result<LedgerTransactionId, AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageFinance),
        "PERMISSION_DENIED",
        FINANCE_ACCESS_DENIED.get(ctx.lang)
    );
    athletica_core::ensure!(
        amount.minor_units.unsigned_abs() <= MAX_POSTING_MINOR_UNITS,
        "FINANCE_AMOUNT_TOO_LARGE",
        LEDGER_VALIDATION.get(ctx.lang)
    );
    let client_id = client.data().id;
    client.lock_for_write(ctx, tx).await?;
    let advance = account(ctx, tx, "advance", Some(client_id)).await?;
    let adjustment = account(ctx, tx, "adjustment", None).await?;
    sqlx::query("SELECT id FROM ledger_accounts WHERE id = $1 AND org_id = $2 FOR UPDATE")
        .bind(advance)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
    let id = LedgerTransactionId::generate();
    sqlx::query(
        "INSERT INTO ledger_transactions (id, org_id, kind, occurred_on, comment, created_by, advance_used, created_at)
         VALUES ($1, $2, 'adjustment', $3, $4, $5, 0, $6)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(occurred_on.to_sqlx())
    .bind(kotlin_trim(note))
    .bind(ctx.employee.id)
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await?;
    for (account, posting) in [(advance, -amount), (adjustment, amount)] {
        sqlx::query(
            "INSERT INTO ledger_postings (transaction_id, account_id, amount) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(account)
        .bind(posting.to_db())
        .execute(&mut *tx)
        .await?;
    }
    let data = json!({
        "amount": amount.minor_units,
        "currency": amount.currency.code(),
        "note": note,
    });
    audit::log(
        ctx,
        tx,
        AuditAction::BalanceAdjust,
        "client",
        client_id,
        Some(data),
    )
    .await?;
    Ok(id)
}

/// Счёт вида [kind] клиента [client_id] (без клиента — счёт организации) — `Ledger.account`; создаётся при первом
/// обращении. Клиент другой организации счёта не получает.
async fn account(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    kind: &str,
    client_id: Option<ClientId>,
) -> Result<LedgerAccountId, AppError> {
    sqlx::query(
        "INSERT INTO ledger_accounts (org_id, kind, client_id)
         SELECT $1, $2, $3
         WHERE $3::uuid IS NULL OR EXISTS (SELECT 1 FROM clients WHERE id = $3 AND org_id = $1)
         ON CONFLICT ON CONSTRAINT uq_ledger_account_owner DO NOTHING",
    )
    .bind(ctx.org_id)
    .bind(kind)
    .bind(client_id)
    .execute(&mut *tx)
    .await?;
    Ok(sqlx::query_scalar(
        "SELECT id FROM ledger_accounts
         WHERE org_id = $1 AND kind = $2 AND client_id IS NOT DISTINCT FROM $3
           AND cash_account_id IS NULL AND sale_id IS NULL AND article_id IS NULL",
    )
    .bind(ctx.org_id)
    .bind(kind)
    .bind(client_id)
    .fetch_one(tx)
    .await?)
}
