//! Кассы и статьи ДДС — аналог `CashAccounts`/`CashArticles` в части, которую требуют операции с деньгами
//! (`byId`, `activeById`, `system`, проверка доступа к кассам транзакций). Справочники касс и статей переводятся
//! задачей 9.2.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{CashDirection, from_db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, CashAccountId, CashArticleId, LedgerTransactionId};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ledger::ledger_error;

/// Касса организации (`CashAccount`) — поля, которые проверяют операции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CashAccount {
    /// Филиал кассы; `None` — касса всей организации.
    pub branch_id: Option<BranchId>,
    /// Касса в архиве.
    pub archived: bool,
}

/// Касса [id] организации (`CashAccounts.byId`): нет — `CASH_ACCOUNT_NOT_FOUND`, касса недоступного сотруднику
/// филиала — `CASH_ACCOUNT_ACCESS_DENIED`.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashAccountId,
) -> Result<CashAccount, AppError> {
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
    Ok(CashAccount {
        branch_id,
        archived,
    })
}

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
    let account = by_id(ctx, tx, id).await?;
    athletica_core::ensure!(
        !account.archived,
        ledger_error(ctx, "CASH_ACCOUNT_ARCHIVED")
    );
    Ok(())
}

/// Проверяет доступ сотрудника ко всем кассам транзакций [ids] (`requireTransactionCashAccess`): сторно доступно
/// и для архивной кассы, но не для кассы недоступного филиала.
pub async fn ensure_transactions_access(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[LedgerTransactionId],
) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = ids.iter().map(|it| it.0).collect();
    let cash_ids: Vec<CashAccountId> = sqlx::query_scalar(
        "SELECT DISTINCT a.cash_account_id FROM ledger_postings p
         JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'cash' AND a.org_id = $1
         JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = $1 WHERE t.id = ANY($2)",
    )
    .bind(ctx.org_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    for id in cash_ids {
        by_id(ctx, tx, id).await?;
    }
    Ok(())
}

/// Статья ДДС (`CashArticle`) — поля, которые проверяют кассовые операции.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashArticle {
    /// Направление движения денег.
    pub direction: CashDirection,
    /// Статья — группа.
    pub is_group: bool,
    /// Код системной статьи.
    pub system_code: Option<String>,
    /// Статья в архиве.
    pub archived: bool,
}

/// Статья [id] организации (`CashArticles.byId`); нет — `CASH_ARTICLE_NOT_FOUND`.
pub async fn article_by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashArticleId,
) -> Result<CashArticle, AppError> {
    let row: Option<(String, bool, Option<String>, bool)> = sqlx::query_as(
        "SELECT direction, is_group, system_code, archived FROM cash_articles WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (direction, is_group, system_code, archived) =
        athletica_core::ensure_some!(row, ledger_error(ctx, "CASH_ARTICLE_NOT_FOUND"));
    Ok(CashArticle {
        direction: from_db_code(&direction.to_uppercase())?,
        is_group,
        system_code,
        archived,
    })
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
