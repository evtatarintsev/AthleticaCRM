//! Баланс организации, запись — аналог `DbOrgBalance`: корректировка оператором (`adjust`), пополнение
//! из платёжного шлюза (`replenish`) и списание за подтверждение входа в кабинет (`charge`). Чтение баланса —
//! проекция `read::org_balance`.

use athletica_core::auth::SystemCtx;
use athletica_core::enums::{OrgBalanceOperationType, db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, RawUuid};
use athletica_core::money::Money;
use athletica_core::values::kotlin_trim;
use i18n::payments::{
    BALANCE_AMOUNT_ZERO, BALANCE_CHARGE_NOT_POSITIVE, BALANCE_CURRENCY_MISMATCH,
    BALANCE_NOTE_REQUIRED, BALANCE_REPLENISH_NOT_POSITIVE,
};
use sqlx::PgConnection;

/// Корректирует баланс организации [ctx] на [amount] с описанием [description] и возвращает баланс после
/// корректировки: положительная сумма — `admin_credit`,
/// отрицательная — `admin_debit`. Сумма в валюте организации и не нулевая, описание не пустое; тексты ошибок —
/// русские. Платформенный аудит записывает вызывающий обработчик в этой же транзакции.
pub async fn adjust(
    ctx: &SystemCtx,
    tx: &mut PgConnection,
    amount: Money,
    description: &str,
) -> Result<Money, AppError> {
    let lang = athletica_core::lang::Lang::Ru;
    athletica_core::ensure!(
        amount.currency == ctx.currency,
        "BALANCE_CURRENCY_MISMATCH",
        BALANCE_CURRENCY_MISMATCH.get(lang)
    );
    athletica_core::ensure!(
        !amount.is_zero(),
        "BALANCE_AMOUNT_ZERO",
        BALANCE_AMOUNT_ZERO.get(lang)
    );
    athletica_core::ensure!(
        !kotlin_trim(description).is_empty(),
        "BALANCE_DESCRIPTION_REQUIRED",
        BALANCE_NOTE_REQUIRED.get(lang)
    );
    let kind = if amount.is_positive() {
        OrgBalanceOperationType::AdminCredit
    } else {
        OrgBalanceOperationType::AdminDebit
    };
    journaled(ctx, tx, amount, kind, description).await
}

/// Зачисляет [amount] из платёжного шлюза на баланс организации [ctx] с описанием [description] — операция
/// `replenishment`. Только для системных обработчиков (вебхук): сумма в валюте организации, положительная,
/// описание не пустое; тексты ошибок — русские, как у системного контекста Kotlin.
pub async fn replenish(
    ctx: &SystemCtx,
    tx: &mut PgConnection,
    amount: Money,
    description: &str,
) -> Result<(), AppError> {
    let lang = athletica_core::lang::Lang::Ru;
    athletica_core::ensure!(
        amount.currency == ctx.currency,
        "BALANCE_CURRENCY_MISMATCH",
        BALANCE_CURRENCY_MISMATCH.get(lang)
    );
    athletica_core::ensure!(
        amount.is_positive(),
        "BALANCE_AMOUNT_NOT_POSITIVE",
        BALANCE_REPLENISH_NOT_POSITIVE.get(lang)
    );
    athletica_core::ensure!(
        !kotlin_trim(description).is_empty(),
        "BALANCE_DESCRIPTION_REQUIRED",
        BALANCE_NOTE_REQUIRED.get(lang)
    );
    journaled(
        ctx,
        tx,
        amount,
        OrgBalanceOperationType::Replenishment,
        description,
    )
    .await?;
    Ok(())
}

/// Списывает [amount] с баланса организации [ctx] за подтверждение входа в кабинет клиента (операция
/// `login_verification`) с описанием [description] и возвращает баланс сразу после списания, посчитанный под
/// блокировкой баланса организации. Сумма в валюте организации и положительна; баланс может уйти в минус.
pub async fn charge(
    ctx: &SystemCtx,
    tx: &mut PgConnection,
    amount: Money,
    description: &str,
) -> Result<Money, AppError> {
    let lang = athletica_core::lang::Lang::Ru;
    athletica_core::ensure!(
        amount.currency == ctx.currency,
        "BALANCE_CURRENCY_MISMATCH",
        BALANCE_CURRENCY_MISMATCH.get(lang)
    );
    athletica_core::ensure!(
        amount.is_positive(),
        "BALANCE_AMOUNT_NOT_POSITIVE",
        BALANCE_CHARGE_NOT_POSITIVE.get(lang)
    );
    journaled(
        ctx,
        tx,
        -amount,
        OrgBalanceOperationType::LoginVerification,
        description,
    )
    .await
}

/// Блокирует записи баланса [org_id] до завершения транзакции.
pub async fn lock(tx: &mut PgConnection, org_id: OrgId) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('org_balance'), hashtext($1::text))")
        .bind(org_id)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Пишет в журнал организации [ctx] операцию [amount] типа [kind] с описанием [description] и возвращает баланс
/// после неё. Записи одной
/// организации идут по очереди под тем же `pg_advisory_xact_lock`, что у Kotlin, поэтому `balance_after`
/// учитывает все предыдущие записи, даже параллельные и записанные другим сервером.
async fn journaled(
    ctx: &SystemCtx,
    tx: &mut PgConnection,
    amount: Money,
    kind: OrgBalanceOperationType,
    description: &str,
) -> Result<Money, AppError> {
    lock(tx, ctx.org_id).await?;
    let after: rust_decimal::Decimal = sqlx::query_scalar(
        "INSERT INTO org_balance_journal (id, org_id, amount, balance_after, operation_type, description)
         VALUES (
             $1, $2, $3,
             COALESCE((SELECT SUM(j.amount) FROM org_balance_journal j WHERE j.org_id = $2), 0) + $3,
             $4::org_balance_operation_type, $5
         )
         RETURNING balance_after",
    )
    .bind(RawUuid::generate())
    .bind(ctx.org_id)
    .bind(amount.to_db())
    .bind(db_code(kind))
    .bind(description)
    .fetch_one(tx)
    .await?;
    Money::from_db(after, ctx.currency)
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::money::Currency;
    use athletica_core::testing::TestDb;
    use rust_decimal::Decimal;

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Записи журнала организации: сумма, баланс после, тип — по порядку записи.
    async fn journal(db: &TestDb, ctx: &SystemCtx) -> Vec<(Decimal, Decimal, String)> {
        sqlx::query_as(
            "SELECT amount, balance_after, operation_type::text FROM org_balance_journal
             WHERE org_id = $1 ORDER BY created_at, id",
        )
        .bind(ctx.org_id)
        .fetch_all(&db.pool)
        .await
        .unwrap()
    }

    async fn system(db: &TestDb) -> SystemCtx {
        let ctx = db.ctx().await.unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        crate::org::system_ctx(&mut conn, ctx.org_id).await.unwrap()
    }

    /// `OrgBalanceReplenishTest`: пополнение — запись `replenishment`, баланс после копится по записям.
    #[tokio::test]
    async fn replenish_journals_replenishment_and_accumulates_balance() {
        let db = TestDb::new().await.unwrap();
        let ctx = system(&db).await;
        for (amount, text) in [(10_000, "Первое пополнение"), (20_000, "Второе пополнение")]
        {
            let mut tx = db.pool.begin().await.unwrap();
            replenish(&ctx, &mut tx, rub(amount), text).await.unwrap();
            tx.commit().await.unwrap();
        }
        let other = system(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        replenish(&other, &mut tx, rub(500), "Чужая").await.unwrap();
        tx.commit().await.unwrap();

        assert_eq!(
            journal(&db, &ctx).await,
            [
                (
                    Decimal::new(10_000, 2),
                    Decimal::new(10_000, 2),
                    "replenishment".to_owned()
                ),
                (
                    Decimal::new(20_000, 2),
                    Decimal::new(30_000, 2),
                    "replenishment".to_owned()
                ),
            ]
        );
    }

    /// `adjust`: зачисление и списание — `admin_credit`/`admin_debit`, баланс после копится; ноль, чужая валюта и
    /// пустое описание отклоняются без записи.
    #[tokio::test]
    async fn adjust_journals_admin_credit_and_debit() {
        let db = TestDb::new().await.unwrap();
        let ctx = system(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            adjust(&ctx, &mut tx, rub(100_000), "Пополнение")
                .await
                .unwrap(),
            rub(100_000)
        );
        assert_eq!(
            adjust(&ctx, &mut tx, rub(-25_050), "Списание")
                .await
                .unwrap(),
            rub(74_950)
        );
        for (amount, text, code) in [
            (rub(0), "Ноль", "BALANCE_AMOUNT_ZERO"),
            (
                Money::new(100, Currency::Usd),
                "Доллары",
                "BALANCE_CURRENCY_MISMATCH",
            ),
            (rub(100), " ", "BALANCE_DESCRIPTION_REQUIRED"),
        ] {
            let error = adjust(&ctx, &mut tx, amount, text).await.unwrap_err();
            assert_eq!(error.code(), code, "{text}");
        }
        tx.commit().await.unwrap();
        assert_eq!(
            journal(&db, &ctx).await,
            [
                (
                    Decimal::new(100_000, 2),
                    Decimal::new(100_000, 2),
                    "admin_credit".to_owned()
                ),
                (
                    Decimal::new(-25_050, 2),
                    Decimal::new(74_950, 2),
                    "admin_debit".to_owned()
                ),
            ]
        );
    }

    #[tokio::test]
    async fn replenish_rejects_bad_amount_currency_and_description() {
        let db = TestDb::new().await.unwrap();
        let ctx = system(&db).await;
        let cases = [
            (rub(0), "Нулевое", "BALANCE_AMOUNT_NOT_POSITIVE"),
            (rub(-10_000), "Отрицательное", "BALANCE_AMOUNT_NOT_POSITIVE"),
            (
                Money::new(100, Currency::Usd),
                "Доллары",
                "BALANCE_CURRENCY_MISMATCH",
            ),
            (rub(100), " \t", "BALANCE_DESCRIPTION_REQUIRED"),
        ];
        for (amount, text, code) in cases {
            let mut tx = db.pool.begin().await.unwrap();
            let error = replenish(&ctx, &mut tx, amount, text).await.unwrap_err();
            assert_eq!(error.code(), code, "{text}");
        }
        assert!(journal(&db, &ctx).await.is_empty());
    }
}
