//! Справочники касс и статей ДДС — аналог `DbCashAccountBalancesView` и `DbCashArticlesView`.

use api::generated::models::{
    CashAccountBalancesResponse, CashAccountSchema, CashArticleSchema, CashArticlesResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::from_db_code;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, CashAccountId, CashArticleId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use i18n::finance::FINANCE_ACCESS_DENIED;
use rust_decimal::Decimal;
use sqlx::PgConnection;

use crate::sales::CASH_ACCESS_SQL;

/// Проверяет, что у сотрудника есть хотя бы одно право финансов: приём оплат, управление или просмотр
/// (`requireAnyFinancePermission`).
fn require_finance_reader(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        [
            UserPermission::CanAcceptPayments,
            UserPermission::CanManageFinance,
            UserPermission::CanViewFinance,
        ]
        .into_iter()
        .any(|it| ctx.has_permission(it)),
        "PERMISSION_DENIED",
        FINANCE_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Строка кассы: id, название, вид, филиал, архив, остаток.
type CashAccountRow = (
    CashAccountId,
    String,
    String,
    Option<BranchId>,
    bool,
    Decimal,
);

/// Кассы организации [ctx], доступные сотруднику, с остатками — суммой проводок по счёту кассы, и их итог:
/// сначала действующие, по названию.
pub async fn balances(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<CashAccountBalancesResponse, AppError> {
    require_finance_reader(ctx)?;
    let access = CASH_ACCESS_SQL.replace("$2", "$1").replace("$4", "$2");
    let rows: Vec<CashAccountRow> = sqlx::query_as(&format!(
        "SELECT c.id, c.name, c.kind, c.branch_id, c.archived, COALESCE(SUM(p.amount), 0) AS balance
         FROM cash_accounts c
         LEFT JOIN ledger_accounts a ON a.cash_account_id = c.id AND a.org_id = c.org_id AND a.kind = 'cash'
         LEFT JOIN ledger_postings p ON p.account_id = a.id
         WHERE c.org_id = $1 AND {access}
         GROUP BY c.id ORDER BY c.archived, c.name, c.id"
    ))
    .bind(ctx.org_id)
    .bind(ctx.employee.id)
    .fetch_all(conn)
    .await?;
    let accounts = rows
        .into_iter()
        .map(|(id, name, kind, branch_id, archived, balance)| {
            Ok(CashAccountSchema {
                id,
                name,
                kind: from_db_code(&kind.to_uppercase())?,
                branch_id,
                archived,
                balance: Money::from_db(balance, ctx.currency)?,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let total = Money::sum(accounts.iter().map(|it| it.balance), ctx.currency);
    Ok(CashAccountBalancesResponse { accounts, total })
}

/// Строка статьи: id, название, направление, группа, признак группы, системный код, архив.
type CashArticleRow = (
    CashArticleId,
    String,
    String,
    Option<CashArticleId>,
    bool,
    Option<String>,
    bool,
);

/// Статьи ДДС организации [ctx]: по направлению, действующие раньше архивных, по названию.
pub async fn articles(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<CashArticlesResponse, AppError> {
    require_finance_reader(ctx)?;
    let rows: Vec<CashArticleRow> = sqlx::query_as(
        "SELECT id, name, direction, parent_id, is_group, system_code, archived FROM cash_articles
         WHERE org_id = $1 ORDER BY direction, archived, name, id",
    )
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    let articles = rows
        .into_iter()
        .map(
            |(id, name, direction, parent_id, is_group, system_code, archived)| {
                Ok(CashArticleSchema {
                    id,
                    name,
                    direction: from_db_code(&direction.to_uppercase())?,
                    parent_id,
                    is_group,
                    system_code,
                    archived,
                })
            },
        )
        .collect::<Result<_, AppError>>()?;
    Ok(CashArticlesResponse { articles })
}
