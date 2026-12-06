//! Кассы и статьи ДДС — аналог `CashAccounts`/`CashArticles` в части, которую требует оплата клиента
//! (`activeById`, `system`). Справочники касс и статей переводятся задачей 9.2.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, CashAccountId, CashArticleId};
use sqlx::PgConnection;

use crate::ledger::ledger_error;

/// Проверяет, что касса [id] организации есть, доступна сотруднику (касса филиала — при доступе к нему) и не в
/// архиве, и блокирует её от архивации до конца транзакции (`CashAccounts.activeById`): `CASH_ACCOUNT_NOT_FOUND`,
/// `CASH_ACCOUNT_ACCESS_DENIED`, `CASH_ACCOUNT_ARCHIVED`.
pub async fn ensure_active(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashAccountId,
) -> Result<(), AppError> {
    sqlx::query("SELECT id FROM cash_accounts WHERE id = $1 AND org_id = $2 FOR SHARE")
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
    let row: Option<(Option<BranchId>, bool)> = sqlx::query_as(
        "SELECT branch_id, archived FROM cash_accounts WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (branch_id, archived) =
        athletica_core::ensure_some!(row, ledger_error(ctx, "CASH_ACCOUNT_NOT_FOUND"));
    athletica_core::ensure!(
        branch_id.is_none_or(|it| ctx.employee.has_access_to(it)),
        ledger_error(ctx, "CASH_ACCOUNT_ACCESS_DENIED")
    );
    athletica_core::ensure!(!archived, ledger_error(ctx, "CASH_ACCOUNT_ARCHIVED"));
    Ok(())
}

/// Системная статья организации с кодом [code] (`CashArticles.system`); нет — `CASH_ARTICLE_NOT_FOUND`.
pub async fn system_article(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    code: &str,
) -> Result<CashArticleId, AppError> {
    let id: Option<CashArticleId> =
        sqlx::query_scalar("SELECT id FROM cash_articles WHERE org_id = $1 AND system_code = $2")
            .bind(ctx.org_id)
            .bind(code)
            .fetch_optional(tx)
            .await?;
    Ok(athletica_core::ensure_some!(
        id,
        ledger_error(ctx, "CASH_ARTICLE_NOT_FOUND")
    ))
}
