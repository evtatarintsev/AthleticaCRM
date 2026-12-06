//! Баланс организации — аналог `DbOrgBalances.current` и ответа `OrgBalanceRoutes.kt`. Читается запросом, без кэша
//! (design.md, D18).

use api::generated::models::{OrgBalanceDetailResponse, OrgBalanceJournalEntry};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::from_db_code;
use athletica_core::errors::AppError;
use athletica_core::ids::RawUuid;
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use i18n::finance::ORG_BALANCE_ACCESS_DENIED;
use rust_decimal::Decimal;
use sqlx::PgConnection;

/// Строка журнала: id, сумма, баланс после, тип операции, описание, момент.
type JournalRow = (
    RawUuid,
    Decimal,
    Decimal,
    String,
    String,
    jiff_sqlx::Timestamp,
);

/// Баланс организации [ctx] — сумма журнала — и журнал операций от новых к старым; нужно право
/// `CAN_MANAGE_ORG_BALANCE` (`requireOrgBalanceAccess`).
pub async fn detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<OrgBalanceDetailResponse, AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageOrgBalance),
        "PERMISSION_DENIED",
        ORG_BALANCE_ACCESS_DENIED.get(ctx.lang)
    );
    let rows: Vec<JournalRow> = sqlx::query_as(
        "SELECT id, amount, balance_after, operation_type::text, description, created_at
         FROM org_balance_journal WHERE org_id = $1 ORDER BY created_at DESC",
    )
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    let history = rows
        .into_iter()
        .map(
            |(id, amount, balance_after, operation_type, description, created_at)| {
                Ok(OrgBalanceJournalEntry {
                    id,
                    amount: Money::from_db(amount, ctx.currency)?,
                    balance_after: Money::from_db(balance_after, ctx.currency)?,
                    operation_type: from_db_code(&operation_type)?,
                    description,
                    created_at: Instant(created_at.to_jiff()),
                })
            },
        )
        .collect::<Result<Vec<_>, AppError>>()?;
    Ok(OrgBalanceDetailResponse {
        total_amount: Money::sum(history.iter().map(|it| it.amount), ctx.currency),
        history,
    })
}
