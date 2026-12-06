//! Продажи клиентам — аналог `domain/sales/Sales.kt` в части, которую требует выдача абонемента: оформление
//! продажи и её чтение для оплаты. Отмена, возврат и `SalesApi` — задача 9.1c.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{SaleItemKind, db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, SaleId, SaleItemId};
use athletica_core::money::Money;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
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
}
