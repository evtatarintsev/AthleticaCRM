//! Платежи клиентов — аналог `usecases/finance/ClientPayments`; пока только корректировка аванса, которую делает
//! импорт клиентов. Оплата, выплата и отмена операций переводятся с продажами и финансами (задачи 9.1c, 9.2).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
use i18n::finance::FINANCE_ACCESS_DENIED;
use jiff::Timestamp;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};
use crate::clients::ActiveClient;
use crate::ledger::{Ledger, LedgerOwner, RecordDetails, entries, ledger_error};

/// Корректирует аванс клиента [client] на видимую сумму [amount] с обязательным комментарием [note] сегодняшней
/// датой организации на момент [now]; аванс может уйти в минус. Нужно право `CAN_MANAGE_FINANCE`; нулевая сумма
/// или чужая валюта — `FINANCE_AMOUNT_INVALID`, пустой комментарий — `FINANCE_REASON_REQUIRED`, сумма шире
/// `NUMERIC(18, 2)` — `FINANCE_AMOUNT_TOO_LARGE`. Пишет корректировку в журнал аудита.
pub async fn adjust(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client: &ActiveClient,
    amount: Money,
    note: &str,
    now: Timestamp,
) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageFinance),
        "PERMISSION_DENIED",
        FINANCE_ACCESS_DENIED.get(ctx.lang)
    );
    athletica_core::ensure!(
        amount.currency == ctx.currency && !amount.is_zero(),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    athletica_core::ensure!(
        !note.chars().all(is_kotlin_whitespace),
        ledger_error(ctx, "FINANCE_REASON_REQUIRED")
    );
    let client_id = client.data().id;
    client.lock_for_write(ctx, tx).await?;
    let ledger = Ledger::new(now);
    let advance = ledger
        .account(ctx, tx, LedgerOwner::Advance(client_id))
        .await?;
    ledger.lock(ctx, tx, &[advance]).await?;
    let adjustment = ledger.account(ctx, tx, LedgerOwner::Adjustment).await?;
    let entry = entries::adjustment(ctx, advance, adjustment, amount)?;
    let today = crate::org::today(ctx, tx, now).await?;
    let details = RecordDetails {
        comment: Some(kotlin_trim(note).to_owned()),
        ..RecordDetails::default()
    };
    ledger.record(ctx, tx, &entry, today, details).await?;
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
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::{self, ClientFields};
    use athletica_core::auth::EmployeeCtx;
    use athletica_core::enums::Gender;
    use athletica_core::ids::ClientId;
    use athletica_core::money::Currency;
    use athletica_core::testing::TestDb;
    use athletica_core::values::NonBlankName;

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Сотрудник с правом `CAN_MANAGE_FINANCE`, его строка в базе и активный клиент.
    async fn given(db: &TestDb) -> (EmployeeCtx, ClientId) {
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee
            .permissions
            .granted
            .insert(UserPermission::CanManageFinance);
        db.insert_employee(&ctx).await.unwrap();
        let id = ClientId::generate();
        let fields = ClientFields {
            name: NonBlankName::try_from("Анна".to_owned()).unwrap(),
            avatar_id: None,
            birthday: None,
            gender: Gender::Female,
            lead_source_id: None,
            custom_fields: Vec::new(),
        };
        let mut tx = db.pool.begin().await.unwrap();
        ActiveClient::create(&ctx, &mut tx, id, fields)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        (ctx, id)
    }

    #[tokio::test]
    async fn adjustment_may_overdraw_advance_and_is_audited() {
        let db = TestDb::new().await.unwrap();
        let (ctx, id) = given(&db).await;
        let now: Timestamp = "2026-11-20T09:00:00Z".parse().unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let client = clients::active_by_id(&ctx, &mut tx, id).await.unwrap();
        adjust(&ctx, &mut tx, &client, rub(-50_000), " Old debt ", now)
            .await
            .unwrap();
        let (comment, occurred_on): (String, jiff_sqlx::Date) = sqlx::query_as(
            "SELECT comment, occurred_on FROM ledger_transactions WHERE kind = 'adjustment'",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(comment, "Old debt");
        assert_eq!(occurred_on.to_jiff(), jiff::civil::date(2026, 11, 20));
        let ledger = Ledger::new(now);
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(id))
            .await
            .unwrap();
        assert_eq!(
            ledger.balance(&ctx, &mut tx, advance).await.unwrap(),
            rub(50_000)
        );
        let data: serde_json::Value = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE action_type = 'balance_adjust' AND entity_id = $1",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            data,
            json!({"amount": -50_000, "currency": "RUB", "note": " Old debt "})
        );
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    async fn adjustment_checks_permission_amount_and_reason() {
        let db = TestDb::new().await.unwrap();
        let (ctx, id) = given(&db).await;
        let now: Timestamp = "2026-11-20T09:00:00Z".parse().unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let client = clients::active_by_id(&ctx, &mut tx, id).await.unwrap();
        let mut cashier = ctx.clone();
        cashier.employee.permissions.granted.clear();
        let cases = [
            (&cashier, rub(100), "Причина", "PERMISSION_DENIED"),
            (&ctx, rub(0), "Причина", "FINANCE_AMOUNT_INVALID"),
            (
                &ctx,
                Money::new(100, Currency::Usd),
                "Причина",
                "FINANCE_AMOUNT_INVALID",
            ),
            (&ctx, rub(100), " ", "FINANCE_REASON_REQUIRED"),
            (&ctx, rub(i64::MAX), "Причина", "FINANCE_AMOUNT_TOO_LARGE"),
        ];
        for (ctx, amount, note, code) in cases {
            let error = adjust(ctx, &mut tx, &client, amount, note, now)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code);
        }
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ledger_transactions")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
