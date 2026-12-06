//! Продажи клиентам — аналог `domain/sales/Sales.kt` (документ продажи, переход отмены) и команд
//! `usecases/finance/SaleActions.kt` (возврат и отмена продажи целиком).

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{SaleItemKind, db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    CashAccountId, ClientId, LedgerTransactionId, MembershipId, SaleId, SaleItemId,
};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::PgConnection;

use crate::ledger::{Ledger, LedgerOwner, RecordDetails, entries, ledger_error};

/// Наибольший итог продажи в минорных единицах — предел `NUMERIC(18, 2)` суммы проводки.
const MAX_TOTAL_MINOR: i128 = 999_999_999_999_999_999;

/// Позиция продажи до записи: сумма — количество на цену (`SaleLine`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleLine {
    /// Название позиции.
    pub name: String,
    /// Количество, положительное целое.
    pub quantity: i32,
    /// Цена за единицу, не отрицательная.
    pub unit_price: Money,
}

/// Продажа клиенту; суммы оплаты и возврата — в главной книге.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sale {
    /// Идентификатор продажи.
    pub id: SaleId,
    /// Клиент продажи.
    pub client_id: ClientId,
    /// Итог — сумма позиций.
    pub total: Money,
    /// Продажа отменена (`CancelledSale`).
    pub cancelled: bool,
}

/// Продажа [id] организации [ctx] с итогом по позициям; нет — `SALE_NOT_FOUND`.
pub async fn by_id(ctx: &EmployeeCtx, tx: &mut PgConnection, id: SaleId) -> Result<Sale, AppError> {
    let row: Option<(ClientId, bool, Decimal)> = sqlx::query_as(
        "SELECT s.client_id, s.cancelled_at IS NOT NULL, COALESCE(SUM(i.amount), 0) FROM sales s
         LEFT JOIN sale_items i ON i.sale_id = s.id WHERE s.id = $1 AND s.org_id = $2 GROUP BY s.id",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (client_id, cancelled, total) =
        athletica_core::ensure_some!(row, ledger_error(ctx, "SALE_NOT_FOUND"));
    Ok(Sale {
        id,
        client_id,
        total: Money::from_db(total, ctx.currency)?,
        cancelled,
    })
}

impl Sale {
    /// Переводит действующую продажу в отменённую от имени текущего сотрудника с причиной [reason] в момент [now]
    /// (`Sales.cancel`). Если продажу уже отменили — `SALE_CANCELLED`.
    pub async fn cancel(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        reason: &str,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let updated = sqlx::query(
            "UPDATE sales SET cancelled_at = $1, cancelled_by = $2, cancel_reason = $3
             WHERE id = $4 AND org_id = $5 AND cancelled_at IS NULL",
        )
        .bind(now.to_sqlx())
        .bind(ctx.employee.id)
        .bind(kotlin_trim(reason))
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(tx)
        .await?;
        athletica_core::ensure!(
            updated.rows_affected() == 1,
            ledger_error(ctx, "SALE_CANCELLED")
        );
        Ok(())
    }
}

/// Блокирует клиента продажи [id] и его счета аванса и долга в общем порядке блокировок, затем перечитывает
/// продажу (`Sales.lockActive`); отменённая — `SALE_CANCELLED`.
pub async fn lock_active(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: SaleId,
) -> Result<Sale, AppError> {
    let client_id = by_id(ctx, tx, id).await?.client_id;
    sqlx::query("SELECT id FROM clients WHERE id = $1 AND org_id = $2 FOR UPDATE")
        .bind(client_id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
    let advance = ledger
        .account(ctx, tx, LedgerOwner::Advance(client_id))
        .await?;
    let receivable = ledger
        .account(
            ctx,
            tx,
            LedgerOwner::Receivable {
                sale_id: id,
                client_id,
            },
        )
        .await?;
    ledger.lock(ctx, tx, &[advance, receivable]).await?;
    let sale = by_id(ctx, tx, id).await?;
    athletica_core::ensure!(!sale.cancelled, ledger_error(ctx, "SALE_CANCELLED"));
    Ok(sale)
}

/// Абонементы, выданные позициями продажи [sale_id], в порядке идентификаторов (`Sales.membershipIds`).
async fn membership_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    sale_id: SaleId,
) -> Result<Vec<MembershipId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT m.id FROM memberships m JOIN sale_items i ON i.id = m.sale_item_id
         JOIN sales s ON s.id = i.sale_id WHERE s.id = $1 AND s.org_id = $2 ORDER BY m.id",
    )
    .bind(sale_id)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?)
}

/// Несторнированные проводки по продаже [sale_id] — продажа, оплаты, возвраты и выплаты — в порядке
/// идентификаторов (`Sales.openEntries`).
async fn open_entries(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    sale_id: SaleId,
) -> Result<Vec<LedgerTransactionId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT t.id FROM ledger_transactions t WHERE t.sale_id = $1 AND t.org_id = $2 AND t.kind <> 'reversal'
         AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id) ORDER BY t.id",
    )
    .bind(sale_id)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?)
}

/// Оформляет возврат [amount] по продаже [id] с причиной [reason] книгой [ledger] сегодняшней датой
/// (`SaleActions.returnSale`). Возврат сначала гасит долг по продаже, остаток зачисляется на аванс клиента. Если
/// задана касса [cash_account_id], клиенту выплачивается только зачисленная на аванс часть: погашенный долг
/// деньгами не возвращается. Нужно право `CAN_MANAGE_FINANCE`.
pub async fn return_sale(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: SaleId,
    amount: Money,
    reason: &str,
    cash_account_id: Option<CashAccountId>,
) -> Result<(), AppError> {
    crate::client_payments::require(ctx, UserPermission::CanManageFinance)?;
    athletica_core::ensure!(
        !reason.chars().all(is_kotlin_whitespace),
        ledger_error(ctx, "FINANCE_REASON_REQUIRED")
    );
    athletica_core::ensure!(
        amount.currency == ctx.currency && amount.is_positive(),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    let sale = lock_active(ctx, tx, ledger, id).await?;
    let returned: Decimal = sqlx::query_scalar(
        "SELECT COALESCE(SUM(p.amount), 0) FROM ledger_transactions t
         JOIN ledger_postings p ON p.transaction_id = t.id
         JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'revenue'
         WHERE t.org_id = $1 AND t.sale_id = $2 AND t.kind = 'sale_return'
         AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id)",
    )
    .bind(ctx.org_id)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let returned = Money::from_db(returned, ctx.currency)?;
    athletica_core::ensure!(
        amount <= sale.total - returned,
        ledger_error(ctx, "SALE_RETURN_EXCEEDS_TOTAL")
    );
    let client_id = sale.client_id;
    let receivable = ledger
        .account(
            ctx,
            tx,
            LedgerOwner::Receivable {
                sale_id: id,
                client_id,
            },
        )
        .await?;
    let advance = ledger
        .account(ctx, tx, LedgerOwner::Advance(client_id))
        .await?;
    let debt = ledger.balance(ctx, tx, receivable).await?;
    let revenue = ledger.account(ctx, tx, LedgerOwner::Revenue).await?;
    let entry = entries::sale_return(ctx, revenue, receivable, advance, amount, debt)?;
    let today = crate::org::today(ctx, tx, ledger.now()).await?;
    let reason = kotlin_trim(reason).to_owned();
    let details = RecordDetails {
        sale_id: Some(id),
        comment: Some(reason.clone()),
        ..RecordDetails::default()
    };
    ledger.record(ctx, tx, &entry, today, details).await?;
    let credited = amount - if amount < debt { amount } else { debt };
    if let Some(cash_account_id) = cash_account_id
        && credited.is_positive()
    {
        crate::client_payments::payout(
            ctx,
            tx,
            ledger,
            client_id,
            cash_account_id,
            credited,
            today,
            Some(reason),
            Some(id),
        )
        .await?;
    }
    Ok(())
}

/// Отменяет продажу [id] с причиной [reason] книгой [ledger] (`SaleActions.cancel`): отзывает её абонементы,
/// сторнирует продажу и все несторнированные оплаты, возвраты и выплаты по ней одной операцией. Уже отозванный
/// абонемент пропускается; абонемент, который отозвать нельзя, отклоняет отмену целиком. Нужно право
/// `CAN_MANAGE_FINANCE`.
pub async fn cancel(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: SaleId,
    reason: &str,
) -> Result<(), AppError> {
    crate::client_payments::require(ctx, UserPermission::CanManageFinance)?;
    athletica_core::ensure!(
        !reason.chars().all(is_kotlin_whitespace),
        ledger_error(ctx, "FINANCE_REASON_REQUIRED")
    );
    let sale = lock_active(ctx, tx, ledger, id).await?;
    for membership_id in membership_ids(ctx, tx, id).await? {
        let membership = crate::memberships::by_id(ctx.into(), tx, membership_id).await?;
        if !matches!(membership, crate::memberships::Membership::Revoked(_)) {
            membership.revoke_manually(ctx.into(), tx).await?;
        }
    }
    let entries = open_entries(ctx, tx, id).await?;
    crate::cash_accounts::ensure_transactions_access(ctx, tx, &entries).await?;
    ledger.reverse_all(ctx, tx, &entries, reason).await?;
    sale.cancel(ctx, tx, reason, ledger.now()).await
}

/// Оформляет продажу [id] активному клиенту [client_id] датой [sold_on] с позициями [items] вида [kind] и
/// возвращает идентификаторы позиций (`Sales.create`); ненулевой итог записывает долг клиента и выручку книгой
/// [ledger]. Проверки и коды — как в Kotlin: будущая дата, пустые или негодные позиции, итог шире
/// `NUMERIC(18, 2)`, клиент не активен.
#[allow(clippy::too_many_arguments)]
pub async fn create(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: SaleId,
    client_id: ClientId,
    sold_on: Date,
    items: &[SaleLine],
    kind: SaleItemKind,
) -> Result<Vec<SaleItemId>, AppError> {
    let today = crate::org::today(ctx, tx, ledger.now()).await?;
    athletica_core::ensure!(sold_on <= today, ledger_error(ctx, "FINANCE_FUTURE_DATE"));
    athletica_core::ensure!(!items.is_empty(), ledger_error(ctx, "SALE_ITEMS_REQUIRED"));
    athletica_core::ensure!(
        items.iter().all(|it| {
            !it.name.chars().all(is_kotlin_whitespace)
                && kotlin_trim(&it.name).encode_utf16().count() <= 255
                && it.quantity > 0
                && it.unit_price.currency == ctx.currency
                && !it.unit_price.is_negative()
        }),
        ledger_error(ctx, "SALE_ITEM_INVALID")
    );
    let total_minor: i128 = items
        .iter()
        .map(|it| i128::from(it.unit_price.minor_units) * i128::from(it.quantity))
        .sum();
    athletica_core::ensure!(
        total_minor <= MAX_TOTAL_MINOR,
        ledger_error(ctx, "SALE_AMOUNT_TOO_LARGE")
    );
    let active: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM clients WHERE id = $1 AND org_id = $2 AND state = 'ACTIVE' FOR UPDATE",
    )
    .bind(client_id)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    athletica_core::ensure!(
        active.is_some(),
        ledger_error(ctx, "SALE_CLIENT_NOT_ACTIVE")
    );
    sqlx::query(
        "INSERT INTO sales (id, org_id, client_id, sold_on, created_by) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(client_id)
    .bind(sold_on.to_sqlx())
    .bind(ctx.employee.id)
    .execute(&mut *tx)
    .await?;
    let kind = db_code(kind).to_lowercase();
    let mut ids = Vec::with_capacity(items.len());
    for item in items {
        let item_id = SaleItemId::generate();
        let amount = Money::new(
            item.unit_price.minor_units * i64::from(item.quantity),
            ctx.currency,
        );
        sqlx::query(
            "INSERT INTO sale_items (id, sale_id, kind, name, quantity, unit_price, amount)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(item_id)
        .bind(id)
        .bind(&kind)
        .bind(kotlin_trim(&item.name))
        .bind(item.quantity)
        .bind(item.unit_price.to_db())
        .bind(amount.to_db())
        .execute(&mut *tx)
        .await?;
        ids.push(item_id);
    }
    let total = Money::new(i64::try_from(total_minor).unwrap_or(i64::MAX), ctx.currency);
    if !total.is_zero() {
        let receivable = ledger
            .account(
                ctx,
                tx,
                LedgerOwner::Receivable {
                    sale_id: id,
                    client_id,
                },
            )
            .await?;
        let revenue = ledger.account(ctx, tx, LedgerOwner::Revenue).await?;
        let entry = entries::sale(ctx, receivable, revenue, total)?;
        let details = RecordDetails {
            sale_id: Some(id),
            ..RecordDetails::default()
        };
        ledger.record(ctx, tx, &entry, sold_on, details).await?;
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use athletica_core::money::Currency;
    use jiff::civil::date;

    use super::*;
    use crate::testing::MembershipFixture;
    use crate::testing::{FinanceFixture, Issue, advance_payment, cash_payment};

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    fn line(name: &str, quantity: i32, unit_price: Money) -> SaleLine {
        SaleLine {
            name: name.into(),
            quantity,
            unit_price,
        }
    }

    /// Продажа позиций [items] клиенту [client] сотрудником [ctx] датой [sold_on] в транзакции, которая
    /// фиксируется только при успехе.
    async fn create_as(
        f: &MembershipFixture,
        ctx: &EmployeeCtx,
        client: ClientId,
        sold_on: Date,
        items: &[SaleLine],
    ) -> Result<Vec<SaleItemId>, AppError> {
        let mut tx = f.db.pool.begin().await.unwrap();
        let ledger = Ledger::new(MembershipFixture::noon(date(2026, 10, 16)).unwrap());
        let result = create(
            ctx,
            &mut tx,
            &ledger,
            SaleId::generate(),
            client,
            sold_on,
            items,
            SaleItemKind::Service,
        )
        .await;
        if result.is_ok() {
            tx.commit().await.unwrap();
        }
        result
    }

    async fn count(f: &MembershipFixture, table: &str) -> i64 {
        sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&f.db.pool)
            .await
            .unwrap()
    }

    /// «бесплатная продажа и пустые позиции» (`FinanceTest`): нулевой итог не пишет проводку.
    #[tokio::test]
    async fn free_sale_records_no_ledger_entry() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let items = create_as(
            &f,
            &f.ctx,
            client,
            date(2026, 10, 16),
            &[line(" Пробное ", 1, rub(0))],
        )
        .await
        .unwrap();
        assert_eq!(items.len(), 1);
        let name: String = sqlx::query_scalar("SELECT name FROM sale_items")
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
        assert_eq!(name, "Пробное");
        assert_eq!(count(&f, "ledger_transactions").await, 0);
    }

    /// Отказы `Sales.create` в порядке проверок Kotlin; ни продажа, ни проводка не остаются.
    #[tokio::test]
    async fn invalid_sales_are_rejected_and_not_stored() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let archived = f.client().await.unwrap();
        sqlx::query("UPDATE clients SET state = 'ARCHIVED' WHERE id = $1")
            .bind(archived)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let (other, _) = f.other_org().await.unwrap();
        let foreign = f.client_of(&other).await.unwrap();
        let today = date(2026, 10, 16);
        let service = [line("Service", 1, rub(100))];
        let cases: Vec<(ClientId, Date, Vec<SaleLine>, &str)> = vec![
            (
                client,
                date(2026, 10, 17),
                service.to_vec(),
                "FINANCE_FUTURE_DATE",
            ),
            (client, today, Vec::new(), "SALE_ITEMS_REQUIRED"),
            (
                client,
                today,
                vec![line(" ", 1, rub(100))],
                "SALE_ITEM_INVALID",
            ),
            (
                client,
                today,
                vec![line(&"я".repeat(256), 1, rub(100))],
                "SALE_ITEM_INVALID",
            ),
            (
                client,
                today,
                vec![line("Service", 0, rub(100))],
                "SALE_ITEM_INVALID",
            ),
            (
                client,
                today,
                vec![line("Service", 1, rub(-1))],
                "SALE_ITEM_INVALID",
            ),
            (
                client,
                today,
                vec![line("Service", 1, Money::new(100, Currency::Usd))],
                "SALE_ITEM_INVALID",
            ),
            (
                client,
                today,
                vec![line("Service", 2, rub(500_000_000_000_000_000))],
                "SALE_AMOUNT_TOO_LARGE",
            ),
            (archived, today, service.to_vec(), "SALE_CLIENT_NOT_ACTIVE"),
            (foreign, today, service.to_vec(), "SALE_CLIENT_NOT_ACTIVE"),
        ];
        for (client, sold_on, items, code) in cases {
            let error = create_as(&f, &f.ctx, client, sold_on, &items)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code, "{items:?}");
        }
        assert_eq!(count(&f, "sales").await, 0);
        assert_eq!(count(&f, "ledger_transactions").await, 0);
    }

    /// Возврат [amount] по продаже [sale] с выплатой из кассы [payout] сотрудником фикстуры.
    async fn return_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        sale: SaleId,
        amount: Money,
        payout: Option<CashAccountId>,
    ) -> Result<(), AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| return_sale(ctx, tx, &ledger, sale, amount, "Return", payout).await)
            .await
            .unwrap()
    }

    async fn return_of(
        p: &FinanceFixture,
        sale: SaleId,
        amount: Money,
        payout: Option<CashAccountId>,
    ) -> Result<(), AppError> {
        return_as(p, &p.f.ctx, sale, amount, payout).await
    }

    /// Отмена продажи [sale] сотрудником [ctx] с причиной [reason].
    async fn cancel_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        sale: SaleId,
        reason: &str,
    ) -> Result<(), AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| cancel(ctx, tx, &ledger, sale, reason).await)
            .await
            .unwrap()
    }

    async fn cancel_of(p: &FinanceFixture, sale: SaleId) -> Result<(), AppError> {
        cancel_as(p, &p.f.ctx, sale, "Error").await
    }

    /// Сторно оплаты [id] сотрудником фикстуры.
    async fn reverse_payment(p: &FinanceFixture, id: LedgerTransactionId) -> Result<(), AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| {
            crate::client_payments::reverse(&p.f.ctx, tx, &ledger, id, "Wrong payment")
                .await
                .map(|_| ())
        })
        .await
        .unwrap()
    }

    /// Продажа выданного клиенту фикстуры абонемента.
    async fn membership_sale(p: &FinanceFixture) -> (MembershipId, SaleId) {
        let membership = p.f.issue(p.client, Issue::default()).await.unwrap();
        let id = membership.terms().id;
        let sale: SaleId = sqlx::query_scalar(
            "SELECT i.sale_id FROM memberships m JOIN sale_items i ON i.id = m.sale_item_id WHERE m.id = $1",
        )
        .bind(id)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        (id, sale)
    }

    async fn cancel_row(
        p: &FinanceFixture,
        sale: SaleId,
    ) -> Option<(String, athletica_core::ids::EmployeeId)> {
        sqlx::query_as("SELECT cancel_reason, cancelled_by FROM sales WHERE id = $1 AND cancelled_at IS NOT NULL")
            .bind(sale)
            .fetch_optional(&p.f.db.pool)
            .await
            .unwrap()
    }

    /// «возврат сначала гасит долг затем зачисляет аванс и выплачивает» (`FinanceTest`).
    #[tokio::test]
    async fn return_reduces_debt_then_credits_advance_and_pays_out() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(450_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(200_000)))
            .await
            .unwrap()
            .unwrap();
        return_of(&p, id, rub(300_000), None).await.unwrap();
        assert_eq!(p.debt(id).await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(50_000));
        let error = return_of(&p, id, rub(200_000), None).await.unwrap_err();
        assert_eq!(error.code(), "SALE_RETURN_EXCEEDS_TOTAL");
        return_of(&p, id, rub(100_000), Some(p.cash)).await.unwrap();
        assert_eq!(p.advance().await.unwrap(), rub(50_000));
        assert_eq!(p.cash_total().await.unwrap(), rub(100_000));
        let (sale, comment): (Option<SaleId>, String) = sqlx::query_as(
            "SELECT sale_id, comment FROM ledger_transactions WHERE kind = 'payout'",
        )
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!((sale, comment.as_str()), (Some(id), "Return"));
        let ledger = FinanceFixture::ledger().unwrap();
        let error = p
            .attempt(async |tx| {
                crate::client_payments::payout(
                    &p.f.ctx,
                    tx,
                    &ledger,
                    p.client,
                    p.cash,
                    rub(80_000),
                    FinanceFixture::today(),
                    None,
                    None,
                )
                .await
            })
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.code(), "FINANCE_INSUFFICIENT_ADVANCE");
    }

    /// «возврат с выплатой по частично оплаченной продаже выплачивает только зачисленное на аванс» и «возврат с
    /// выплатой по неоплаченной продаже только гасит долг» (`FinanceTest`).
    #[tokio::test]
    async fn return_with_payout_pays_out_only_credited_part() {
        let p = FinanceFixture::new().await.unwrap();
        p.pay(None, cash_payment(p.cash, rub(250_000)))
            .await
            .unwrap()
            .unwrap();
        let id = p.sale(rub(450_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(200_000)))
            .await
            .unwrap()
            .unwrap();
        return_of(&p, id, rub(300_000), Some(p.cash)).await.unwrap();
        assert_eq!(p.debt(id).await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(250_000));
        assert_eq!(p.cash_total().await.unwrap(), rub(400_000));

        let unpaid = p.sale(rub(450_000)).await.unwrap();
        return_of(&p, unpaid, rub(100_000), Some(p.cash))
            .await
            .unwrap();
        assert_eq!(p.debt(unpaid).await.unwrap(), rub(350_000));
        assert_eq!(p.advance().await.unwrap(), rub(250_000));
        assert_eq!(p.cash_total().await.unwrap(), rub(400_000));
    }

    /// «после полного и частичного возврата с выплатой и без неё оплата отдельно не отменяется» (`FinanceTest`):
    /// сторно оплаты — `PAYMENT_HAS_RETURN`, отмена продажи возвращает всё.
    #[tokio::test]
    async fn payment_with_return_is_not_reversed_alone_but_sale_cancels() {
        let p = FinanceFixture::new().await.unwrap();
        for (amount, payout) in [
            (50_000, None),
            (100_000, None),
            (50_000, Some(p.cash)),
            (100_000, Some(p.cash)),
        ] {
            let id = p.sale(rub(100_000)).await.unwrap();
            let payment = p
                .pay(Some(id), cash_payment(p.cash, rub(100_000)))
                .await
                .unwrap()
                .unwrap();
            return_of(&p, id, rub(amount), payout).await.unwrap();
            let advance = p.advance().await.unwrap();
            let error = reverse_payment(&p, payment).await.unwrap_err();
            assert_eq!(error.code(), "PAYMENT_HAS_RETURN");
            assert_eq!(p.advance().await.unwrap(), advance);
            cancel_of(&p, id).await.unwrap();
            assert!(cancel_row(&p, id).await.is_some());
            assert_eq!(p.advance().await.unwrap(), rub(0));
            assert_eq!(p.debt(id).await.unwrap(), rub(0));
            assert_eq!(p.cash_total().await.unwrap(), rub(0));
        }
    }

    /// «после расходования возвращённого аванса исходная оплата не отменяется» (`FinanceTest`).
    #[tokio::test]
    async fn spent_returned_advance_keeps_original_payment() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(100_000)).await.unwrap();
        let payment = p
            .pay(Some(id), cash_payment(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        return_of(&p, id, rub(100_000), None).await.unwrap();
        let other = p.sale(rub(100_000)).await.unwrap();
        p.pay(Some(other), advance_payment(rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        assert!(reverse_payment(&p, payment).await.is_err());
        assert_eq!(p.debt(id).await.unwrap(), rub(0));
        assert_eq!(p.debt(other).await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(0));
    }

    /// «одновременные возврат и отмена оплаты не создают лишний долг» (`FinanceTest`).
    #[tokio::test]
    async fn concurrent_return_and_payment_reversal_keep_debt_consistent() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(100_000)).await.unwrap();
        let payment = p
            .pay(Some(id), cash_payment(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let (reversal, refund) = tokio::join!(
            reverse_payment(&p, payment),
            return_of(&p, id, rub(100_000), None),
        );
        refund.unwrap();
        let reversed = reversal.is_ok();
        assert_eq!(p.debt(id).await.unwrap(), rub(0));
        assert_eq!(
            p.advance().await.unwrap(),
            rub(if reversed { 0 } else { 100_000 })
        );
    }

    /// «возврат с выплатой и одновременная оплата клиента не блокируют друг друга» (`FinanceTest`): возврат ждёт
    /// блокировку клиента, взятую оплатой, и оба завершаются.
    #[tokio::test]
    async fn return_with_payout_waits_for_concurrent_payment() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(100_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let ledger = FinanceFixture::ledger().unwrap();
        let mut payment_tx = p.f.db.pool.begin().await.unwrap();
        crate::clients::active_by_id(&p.f.ctx, &mut payment_tx, p.client)
            .await
            .unwrap()
            .lock_for_write(&p.f.ctx, &mut payment_tx)
            .await
            .unwrap();
        let mut refund_tx = p.f.db.pool.begin().await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *refund_tx)
            .await
            .unwrap();
        let refund = async {
            return_sale(
                &p.f.ctx,
                &mut refund_tx,
                &ledger,
                id,
                rub(50_000),
                "Concurrent return",
                Some(p.cash),
            )
            .await
            .unwrap();
            refund_tx.commit().await.unwrap();
        };
        let payment = async {
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                loop {
                    let waiting: Option<bool> = sqlx::query_scalar(
                        "SELECT wait_event_type = 'Lock' FROM pg_stat_activity WHERE pid = $1",
                    )
                    .bind(pid)
                    .fetch_one(&p.f.db.pool)
                    .await
                    .unwrap();
                    if waiting == Some(true) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            crate::client_payments::pay(
                &p.f.ctx,
                &mut payment_tx,
                &ledger,
                None,
                p.client,
                &cash_payment(p.cash, rub(10_000)),
                FinanceFixture::today(),
                None,
            )
            .await
            .unwrap();
            payment_tx.commit().await.unwrap();
        };
        tokio::join!(refund, payment);
        assert_eq!(p.advance().await.unwrap(), rub(10_000));
        assert_eq!(p.cash_total().await.unwrap(), rub(60_000));
    }

    /// «повторная отмена продажи отклоняется» и «переход отмены не срабатывает по уже отменённой продаже»
    /// (`FinanceTest`).
    #[tokio::test]
    async fn sale_is_cancelled_once() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(100_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        cancel_as(&p, &p.f.ctx, id, " Error ").await.unwrap();
        let again = cancel_as(&p, &p.f.ctx, id, "Again").await.unwrap_err();
        assert_eq!(again.code(), "SALE_CANCELLED");
        assert_eq!(
            cancel_row(&p, id).await,
            Some(("Error".to_owned(), p.f.ctx.employee.id))
        );
        let cancelled_at: jiff_sqlx::Timestamp =
            sqlx::query_scalar("SELECT cancelled_at FROM sales WHERE id = $1")
                .bind(id)
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        assert_eq!(
            cancelled_at.to_jiff(),
            FinanceFixture::ledger().unwrap().now()
        );
        assert_eq!(p.cash_total().await.unwrap(), rub(0));

        let other = p.sale(rub(100_000)).await.unwrap();
        let mut tx = p.f.db.pool.begin().await.unwrap();
        let stale = by_id(&p.f.ctx, &mut tx, other).await.unwrap();
        let now = FinanceFixture::ledger().unwrap().now();
        stale.cancel(&p.f.ctx, &mut tx, "First", now).await.unwrap();
        let error = stale
            .cancel(&p.f.ctx, &mut tx, "Second", now)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SALE_CANCELLED");
    }

    /// «отмена продажи сторнирует оплаты и не позволяет потратить переплату дважды» (`FinanceTest`).
    #[tokio::test]
    async fn cancel_cannot_spend_overpayment_twice() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(450_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(500_000)))
            .await
            .unwrap()
            .unwrap();
        let other = p.sale(rub(50_000)).await.unwrap();
        p.pay(Some(other), advance_payment(rub(50_000)))
            .await
            .unwrap()
            .unwrap();
        let error = cancel_of(&p, id).await.unwrap_err();
        assert_eq!(error.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        assert!(cancel_row(&p, id).await.is_none());
        p.pay(None, cash_payment(p.cash, rub(50_000)))
            .await
            .unwrap()
            .unwrap();
        cancel_of(&p, id).await.unwrap();
        assert_eq!(p.debt(id).await.unwrap(), rub(0));
        let error = p
            .pay(Some(id), cash_payment(p.cash, rub(10_000)))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.code(), "SALE_CANCELLED");
    }

    /// «отмена оплаченного абонемента отзывает абонемент и все деньги» и «продажа с уже отозванным абонементом
    /// отменяется» (`FinanceTest`).
    #[tokio::test]
    async fn cancel_revokes_memberships_and_skips_revoked() {
        let p = FinanceFixture::new().await.unwrap();
        let (membership, sale) = membership_sale(&p).await;
        p.pay(Some(sale), cash_payment(p.cash, rub(400_000)))
            .await
            .unwrap()
            .unwrap();
        cancel_of(&p, sale).await.unwrap();
        assert!(matches!(
            p.f.reload(membership).await.unwrap(),
            crate::memberships::Membership::Revoked(_)
        ));
        assert_eq!(p.cash_total().await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(0));

        let (revoked, sale) = membership_sale(&p).await;
        p.attempt(async |tx| {
            crate::memberships::by_id((&p.f.ctx).into(), tx, revoked)
                .await?
                .revoke_manually((&p.f.ctx).into(), tx)
                .await
        })
        .await
        .unwrap()
        .unwrap();
        cancel_of(&p, sale).await.unwrap();
        assert!(cancel_row(&p, sale).await.is_some());
        assert_eq!(p.debt(sale).await.unwrap(), rub(0));
    }

    /// «отмена продажи абонемента со списанием не меняет продажу и оплату» (`FinanceTest`).
    #[tokio::test]
    async fn cancel_with_debited_membership_changes_nothing() {
        let p = FinanceFixture::new().await.unwrap();
        let (membership, sale) = membership_sale(&p).await;
        p.pay(Some(sale), cash_payment(p.cash, rub(400_000)))
            .await
            .unwrap()
            .unwrap();
        let session = p.f.session(FinanceFixture::today()).await.unwrap();
        sqlx::query(
            "INSERT INTO membership_debits (org_id, membership_id, client_id, session_id, kind)
             VALUES ($1, $2, $3, $4, 'REGULAR')",
        )
        .bind(p.f.ctx.org_id)
        .bind(membership)
        .bind(p.client)
        .bind(session)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
        let error = cancel_of(&p, sale).await.unwrap_err();
        assert_eq!(error.code(), "MEMBERSHIP_HAS_DEBITS");
        assert!(cancel_row(&p, sale).await.is_none());
        assert_eq!(p.cash_total().await.unwrap(), rub(400_000));
    }

    /// «возврат с отклонённой выплатой откатывается целиком» (`FinanceTest`) и отказы возврата и отмены: права,
    /// причина, сумма, продажа и касса другой организации.
    #[tokio::test]
    async fn rejected_returns_and_cancels_change_nothing() {
        let p = FinanceFixture::new().await.unwrap();
        let id = p.sale(rub(100_000)).await.unwrap();
        p.pay(Some(id), cash_payment(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign_cash = p.cash_account(other.org_id, None).await.unwrap();
        let foreign_client = p.f.client_of(&other).await.unwrap();
        let mut foreign_tx = p.f.db.pool.begin().await.unwrap();
        let foreign_sale = SaleId::generate();
        create(
            &other,
            &mut foreign_tx,
            &FinanceFixture::ledger().unwrap(),
            foreign_sale,
            foreign_client,
            FinanceFixture::today(),
            &[line("Service", 1, rub(100))],
            SaleItemKind::Service,
        )
        .await
        .unwrap();
        foreign_tx.commit().await.unwrap();
        let mut cashier = p.f.ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        let ctx = &p.f.ctx;
        let returns = [
            (&cashier, id, rub(50_000), None, "PERMISSION_DENIED"),
            (ctx, id, rub(0), None, "FINANCE_AMOUNT_INVALID"),
            (
                ctx,
                id,
                Money::new(100, Currency::Usd),
                None,
                "FINANCE_AMOUNT_INVALID",
            ),
            (ctx, foreign_sale, rub(100), None, "SALE_NOT_FOUND"),
            (
                ctx,
                id,
                rub(50_000),
                Some(CashAccountId::generate()),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                ctx,
                id,
                rub(50_000),
                Some(foreign_cash),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
        ];
        for (ctx, sale, amount, payout, code) in returns {
            let error = return_as(&p, ctx, sale, amount, payout).await.unwrap_err();
            assert_eq!(error.code(), code, "{amount:?} {payout:?}");
        }
        let ledger = FinanceFixture::ledger().unwrap();
        let blank = p
            .attempt(async |tx| return_sale(ctx, tx, &ledger, id, rub(100), " ", None).await)
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(blank.code(), "FINANCE_REASON_REQUIRED");
        let cancels = [
            (&cashier, id, "Error", "PERMISSION_DENIED"),
            (ctx, id, " ", "FINANCE_REASON_REQUIRED"),
            (ctx, foreign_sale, "Error", "SALE_NOT_FOUND"),
        ];
        for (ctx, sale, reason, code) in cancels {
            let error = cancel_as(&p, ctx, sale, reason).await.unwrap_err();
            assert_eq!(error.code(), code, "{reason}");
        }
        let returns: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ledger_transactions WHERE kind IN ('sale_return', 'payout', 'reversal')",
        )
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(returns, 0);
        assert!(cancel_row(&p, foreign_sale).await.is_none());
        assert_eq!(p.advance().await.unwrap(), rub(0));
    }
}
