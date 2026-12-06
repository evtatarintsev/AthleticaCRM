//! Платежи клиентов — аналог `usecases/finance/ClientPayments`: оплата и пополнение аванса, выплата с аванса,
//! корректировка аванса и сторно оплат, выплат и корректировок.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{CashAccountId, ClientId, EmployeeId, LedgerTransactionId, SaleId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
use i18n::finance::{FINANCE_ACCESS_DENIED, PAYMENT_HAS_RETURN};
use jiff::Timestamp;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};
use crate::clients::ActiveClient;
use crate::ledger::{Ledger, LedgerOwner, LedgerPosting, RecordDetails, entries, ledger_error};

/// Оплата (`PaymentInput`): кассовые части и часть с аванса.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Payment {
    /// Кассовые части: касса и сумма.
    pub cash: Vec<(CashAccountId, Money)>,
    /// Часть с аванса; `None` — ноль.
    pub from_advance: Option<Money>,
}

/// Принимает оплату [payment] от клиента [client_id] датой [occurred_on] с комментарием [comment] книгой [ledger]
/// (`ClientPayments.pay`). С продажей [sale_id] оплата гасит её долг, переплата зачисляется на аванс; без продажи —
/// пополняет аванс. Аванс тратится только на долг продажи. Нужно право `CAN_ACCEPT_PAYMENTS`.
#[allow(clippy::too_many_arguments)]
pub async fn pay(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    sale_id: Option<SaleId>,
    client_id: ClientId,
    payment: &Payment,
    occurred_on: jiff::civil::Date,
    comment: Option<String>,
) -> Result<LedgerTransactionId, AppError> {
    require(ctx, UserPermission::CanAcceptPayments)?;
    crate::clients::active_by_id(ctx, tx, client_id)
        .await?
        .lock_for_write(ctx, tx)
        .await?;
    let advance = ledger
        .account(ctx, tx, LedgerOwner::Advance(client_id))
        .await?;
    let receivable = match sale_id {
        Some(sale_id) => Some(
            ledger
                .account(ctx, tx, LedgerOwner::Receivable { sale_id, client_id })
                .await?,
        ),
        None => None,
    };
    let accounts: Vec<_> = std::iter::once(advance).chain(receivable).collect();
    ledger.lock(ctx, tx, &accounts).await?;
    let zero = Money::zero(ctx.currency);
    let debt = match (sale_id, receivable) {
        (Some(sale_id), Some(receivable)) => {
            let sale = crate::sales::by_id(ctx, tx, sale_id).await?;
            athletica_core::ensure!(
                !sale.cancelled && sale.client_id == client_id,
                ledger_error(ctx, "SALE_CANCELLED")
            );
            ledger.balance(ctx, tx, receivable).await?
        }
        _ => zero,
    };
    let from_advance = payment.from_advance.unwrap_or(zero);
    let available = -ledger.balance(ctx, tx, advance).await?;
    athletica_core::ensure!(
        from_advance.currency == ctx.currency
            && !from_advance.is_negative()
            && from_advance <= debt
            && from_advance <= if available > zero { available } else { zero },
        ledger_error(ctx, "FINANCE_INSUFFICIENT_ADVANCE")
    );
    athletica_core::ensure!(
        payment
            .cash
            .iter()
            .all(|(_, amount)| amount.currency == ctx.currency && amount.is_positive()),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    let amount = Money::sum(payment.cash.iter().map(|(_, it)| *it), ctx.currency) + from_advance;
    athletica_core::ensure!(
        amount.is_positive(),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    let article = crate::cash_accounts::system_article(ctx, tx, "client_receipts").await?;
    let mut cash = Vec::with_capacity(payment.cash.len());
    for (cash_account_id, amount) in &payment.cash {
        crate::cash_accounts::ensure_active(ctx, tx, *cash_account_id).await?;
        let account = ledger
            .account(ctx, tx, LedgerOwner::Cash(*cash_account_id))
            .await?;
        cash.push(LedgerPosting::with_article(account, *amount, article));
    }
    let entry = entries::payment(ctx, cash, advance, receivable, from_advance, debt)?;
    let details = RecordDetails {
        sale_id,
        comment,
        advance_used: Some(from_advance),
        ..RecordDetails::default()
    };
    ledger.record(ctx, tx, &entry, occurred_on, details).await
}

/// Отказ в финансовой операции (`financeAccessDenied`).
pub(crate) fn access_denied(ctx: &EmployeeCtx) -> AppError {
    AppError::domain("PERMISSION_DENIED", FINANCE_ACCESS_DENIED.get(ctx.lang))
}

/// Проверяет у сотрудника финансовое право [permission] (`requireFinancePermission`).
pub(crate) fn require(ctx: &EmployeeCtx, permission: UserPermission) -> Result<(), AppError> {
    athletica_core::ensure!(ctx.has_permission(permission), access_denied(ctx));
    Ok(())
}

/// Выплачивает клиенту [client_id] [amount] с аванса из кассы [cash_account_id] датой [occurred_on] с
/// комментарием [comment] книгой [ledger] (`ClientPayments.payout`); [sale_id] — продажа возврата. Нужно право
/// `CAN_MANAGE_FINANCE`; выплата не больше аванса под блокировкой.
#[allow(clippy::too_many_arguments)]
pub async fn payout(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    client_id: ClientId,
    cash_account_id: CashAccountId,
    amount: Money,
    occurred_on: jiff::civil::Date,
    comment: Option<String>,
    sale_id: Option<SaleId>,
) -> Result<LedgerTransactionId, AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    crate::clients::active_by_id(ctx, tx, client_id)
        .await?
        .lock_for_write(ctx, tx)
        .await?;
    athletica_core::ensure!(
        amount.currency == ctx.currency && amount.is_positive(),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    crate::cash_accounts::ensure_active(ctx, tx, cash_account_id).await?;
    let advance = ledger
        .account(ctx, tx, LedgerOwner::Advance(client_id))
        .await?;
    ledger.lock(ctx, tx, &[advance]).await?;
    athletica_core::ensure!(
        amount <= -ledger.balance(ctx, tx, advance).await?,
        ledger_error(ctx, "FINANCE_INSUFFICIENT_ADVANCE")
    );
    let cash = ledger
        .account(ctx, tx, LedgerOwner::Cash(cash_account_id))
        .await?;
    let article = crate::cash_accounts::system_article(ctx, tx, "client_refunds").await?;
    let entry = entries::payout(ctx, advance, cash, amount, article)?;
    let details = RecordDetails {
        sale_id,
        comment,
        ..RecordDetails::default()
    };
    ledger.record(ctx, tx, &entry, occurred_on, details).await
}

/// Сторнирует оплату, выплату или корректировку [id] с причиной [reason] книгой [ledger]
/// (`ClientPayments.reverse`). Управляющий финансами отменяет любую, кассир (`CAN_ACCEPT_PAYMENTS`) — только свою
/// оплату, записанную сегодня в поясе организации. Оплату продажи с возвратом отдельно не отменить.
pub async fn reverse(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: LedgerTransactionId,
    reason: &str,
) -> Result<LedgerTransactionId, AppError> {
    let original: Option<(String, Option<EmployeeId>, jiff_sqlx::Date)> = sqlx::query_as(
        "SELECT kind, created_by,
                (created_at AT TIME ZONE (SELECT timezone FROM organizations WHERE id = $2))::date
         FROM ledger_transactions WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (kind, created_by, created_on) =
        athletica_core::ensure_some!(original, ledger_error(ctx, "LEDGER_TRANSACTION_NOT_FOUND"));
    let payment = kind == "payment";
    let allowed = ctx.has_permission(UserPermission::CanManageFinance)
        || (ctx.has_permission(UserPermission::CanAcceptPayments)
            && payment
            && created_by == Some(ctx.employee.id)
            && created_on.to_jiff() == crate::org::today(ctx, tx, ledger.now()).await?);
    athletica_core::ensure!(allowed, access_denied(ctx));
    athletica_core::ensure!(
        matches!(kind.as_str(), "payment" | "payout" | "adjustment"),
        ledger_error(ctx, "FINANCE_OPERATION_CANNOT_REVERSE")
    );
    if payment {
        sqlx::query(
            "SELECT c.id FROM ledger_transactions t
             JOIN sales s ON s.id = t.sale_id AND s.org_id = t.org_id
             JOIN clients c ON c.id = s.client_id AND c.org_id = s.org_id
             WHERE t.id = $1 AND t.org_id = $2 FOR UPDATE OF c",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
        let has_return: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM ledger_transactions t WHERE t.id = $1 AND t.org_id = $2
             AND EXISTS (SELECT 1 FROM ledger_transactions returned WHERE returned.sale_id = t.sale_id
                 AND returned.org_id = t.org_id AND returned.kind = 'sale_return'
                 AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = returned.id))",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
        athletica_core::ensure!(
            has_return.is_none(),
            "PAYMENT_HAS_RETURN",
            PAYMENT_HAS_RETURN.get(ctx.lang)
        );
    }
    crate::cash_accounts::ensure_transactions_access(ctx, tx, &[id]).await?;
    ledger.reverse(ctx, tx, id, reason).await
}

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
    require(ctx, UserPermission::CanManageFinance)?;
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

    use crate::testing::{
        FinanceFixture as PayFixture, advance_payment as from_advance, cash_payment as cash,
    };

    /// «продажа смешанная оплата переплата и история», «пополнение аванса оплата с аванса»,
    /// «переплата с частью аванса сохраняет исходную часть оплаты» (`FinanceTest`).
    #[tokio::test]
    async fn mixed_payment_overpays_into_advance_and_advance_pays_debt() {
        let p = PayFixture::new().await.unwrap();
        let first = p.sale(rub(450_000)).await.unwrap();
        let payment = Payment {
            cash: vec![(p.cash, rub(200_000)), (p.bank, rub(300_000))],
            from_advance: None,
        };
        p.pay(Some(first), payment).await.unwrap().unwrap();
        assert_eq!(p.debt(first).await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(50_000));

        let second = p.sale(rub(80_000)).await.unwrap();
        p.pay(Some(second), from_advance(rub(50_000)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(p.debt(second).await.unwrap(), rub(30_000));
        assert_eq!(p.advance().await.unwrap(), rub(0));

        p.pay(None, cash(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let mixed = Payment {
            cash: vec![(p.cash, rub(10_000))],
            from_advance: Some(rub(30_000)),
        };
        p.pay(Some(second), mixed).await.unwrap().unwrap();
        assert_eq!(p.debt(second).await.unwrap(), rub(0));
        assert_eq!(p.advance().await.unwrap(), rub(80_000));
        let advance_used: Vec<rust_decimal::Decimal> = sqlx::query_scalar(
            "SELECT COALESCE(advance_used, 0) FROM ledger_transactions WHERE kind = 'payment'
             ORDER BY advance_used",
        )
        .fetch_all(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(
            advance_used,
            [0, 0, 300, 500].map(rust_decimal::Decimal::from)
        );
    }

    /// Отказы `ClientPayments.pay` в порядке проверок Kotlin; ни одна проводка не остаётся.
    #[tokio::test]
    async fn invalid_payments_are_rejected_and_not_recorded() {
        let p = PayFixture::new().await.unwrap();
        let sale = p.sale(rub(80_000)).await.unwrap();
        let other_client = p.f.client().await.unwrap();
        let archived = p.cash_account(p.f.ctx.org_id, None).await.unwrap();
        sqlx::query("UPDATE cash_accounts SET archived = true WHERE id = $1")
            .bind(archived)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign = p.cash_account(other.org_id, None).await.unwrap();
        let foreign_client = p.f.client_of(&other).await.unwrap();
        let mut cashier = p.f.ctx.clone();
        cashier.employee.is_owner = false;
        let paid = rub(10_000);
        let cases = [
            (
                &cashier,
                Some(sale),
                p.client,
                cash(p.cash, paid),
                "PERMISSION_DENIED",
            ),
            (
                &p.f.ctx,
                Some(sale),
                foreign_client,
                cash(p.cash, paid),
                "CLIENT_NOT_FOUND",
            ),
            (
                &p.f.ctx,
                Some(sale),
                other_client,
                cash(p.cash, paid),
                "LEDGER_ACCOUNT_NOT_FOUND",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                from_advance(paid),
                "FINANCE_INSUFFICIENT_ADVANCE",
            ),
            (
                &p.f.ctx,
                None,
                p.client,
                from_advance(rub(0)),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                from_advance(rub(-1)),
                "FINANCE_INSUFFICIENT_ADVANCE",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(p.cash, rub(0)),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(p.cash, rub(-100)),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(p.cash, Money::new(100, Currency::Usd)),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                Payment::default(),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(CashAccountId::generate(), paid),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(foreign, paid),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                &p.f.ctx,
                Some(sale),
                p.client,
                cash(archived, paid),
                "CASH_ACCOUNT_ARCHIVED",
            ),
        ];
        for (ctx, sale, client, payment, code) in cases {
            let error = p
                .pay_as(ctx, sale, client, payment.clone())
                .await
                .unwrap()
                .unwrap_err();
            assert_eq!(error.code(), code, "{payment:?}");
        }
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM ledger_transactions WHERE kind = 'payment'")
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
        assert_eq!(p.debt(sale).await.unwrap(), rub(80_000));
    }

    /// Отменённая продажа и касса чужого филиала не принимают оплату; без системной статьи — `CASH_ARTICLE_NOT_FOUND`.
    #[tokio::test]
    async fn cancelled_sale_other_branch_cash_and_missing_article_are_rejected() {
        let p = PayFixture::new().await.unwrap();
        let sale = p.sale(rub(80_000)).await.unwrap();
        sqlx::query("UPDATE sales SET cancelled_at = '2026-10-16T10:00:00Z', cancelled_by = $2, cancel_reason = 'x' WHERE id = $1")
            .bind(sale)
            .bind(p.f.ctx.employee.id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let error = p
            .pay(Some(sale), cash(p.cash, rub(100)))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.code(), "SALE_CANCELLED");

        let branch = athletica_core::ids::BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Другой')")
            .bind(branch)
            .bind(p.f.ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let other_branch = p.cash_account(p.f.ctx.org_id, Some(branch)).await.unwrap();
        let mut branch_cashier = p.f.ctx.clone();
        branch_cashier.employee.available_branches =
            athletica_core::auth::BranchAccess::Selected(vec![p.f.branch_id]);
        let error = p
            .pay_as(
                &branch_cashier,
                None,
                p.client,
                cash(other_branch, rub(100)),
            )
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.code(), "CASH_ACCOUNT_ACCESS_DENIED");

        sqlx::query("DELETE FROM cash_articles WHERE org_id = $1")
            .bind(p.f.ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let error = p
            .pay(None, cash(p.cash, rub(100)))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(error.code(), "CASH_ARTICLE_NOT_FOUND");
    }

    /// «две одновременные оплаты с аванса не списывают больше остатка» (`FinanceTest`): блокировка счетов
    /// упорядочивает оплаты, вторая видит потраченный аванс.
    #[tokio::test]
    async fn concurrent_advance_payments_do_not_overspend() {
        let p = PayFixture::new().await.unwrap();
        p.pay(None, cash(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let first = p.sale(rub(80_000)).await.unwrap();
        let second = p.sale(rub(80_000)).await.unwrap();
        let (a, b) = tokio::join!(
            p.pay(Some(first), from_advance(rub(80_000))),
            p.pay(Some(second), from_advance(rub(80_000))),
        );
        let results = [a.unwrap(), b.unwrap()];
        assert_eq!(results.iter().filter(|it| it.is_ok()).count(), 1);
        let failed = results.into_iter().find_map(Result::err).unwrap();
        assert_eq!(failed.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        assert_eq!(p.advance().await.unwrap(), rub(20_000));
    }

    /// Выплата [amount] клиенту [client] из кассы [account] сотрудником [ctx].
    async fn payout_as(
        p: &PayFixture,
        ctx: &EmployeeCtx,
        client: ClientId,
        account: CashAccountId,
        amount: Money,
    ) -> Result<LedgerTransactionId, AppError> {
        let ledger = PayFixture::ledger().unwrap();
        p.attempt(async |tx| {
            payout(
                ctx,
                tx,
                &ledger,
                client,
                account,
                amount,
                PayFixture::today(),
                Some("Refund".into()),
                None,
            )
            .await
        })
        .await
        .unwrap()
    }

    /// Сторно [id] сотрудником [ctx] книгой на полдень дня [day].
    async fn reverse_as(
        p: &PayFixture,
        ctx: &EmployeeCtx,
        id: LedgerTransactionId,
        day: jiff::civil::Date,
    ) -> Result<LedgerTransactionId, AppError> {
        let ledger = Ledger::new(crate::testing::MembershipFixture::noon(day).unwrap());
        p.attempt(async |tx| reverse(ctx, tx, &ledger, id, "Mistake").await)
            .await
            .unwrap()
    }

    /// Выплата с аванса и её отказы: права, клиент и касса другой организации, сумма, остаток аванса.
    #[tokio::test]
    async fn payout_is_limited_by_advance_and_scoped_to_org() {
        let p = PayFixture::new().await.unwrap();
        p.pay(None, cash(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign_cash = p.cash_account(other.org_id, None).await.unwrap();
        let foreign_client = p.f.client_of(&other).await.unwrap();
        let mut cashier = p.f.ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        let ctx = &p.f.ctx;
        let cases = [
            (&cashier, p.client, p.cash, rub(100), "PERMISSION_DENIED"),
            (ctx, foreign_client, p.cash, rub(100), "CLIENT_NOT_FOUND"),
            (ctx, p.client, p.cash, rub(0), "FINANCE_AMOUNT_INVALID"),
            (
                ctx,
                p.client,
                p.cash,
                Money::new(100, Currency::Usd),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                ctx,
                p.client,
                foreign_cash,
                rub(100),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                ctx,
                p.client,
                p.cash,
                rub(100_001),
                "FINANCE_INSUFFICIENT_ADVANCE",
            ),
        ];
        for (ctx, client, account, amount, code) in cases {
            let error = payout_as(&p, ctx, client, account, amount)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code, "{amount:?}");
        }
        payout_as(&p, ctx, p.client, p.bank, rub(100_000))
            .await
            .unwrap();
        assert_eq!(p.advance().await.unwrap(), rub(0));
        assert_eq!(p.cash_total().await.unwrap(), rub(0));
        let article: Option<String> = sqlx::query_scalar(
            "SELECT a.system_code FROM ledger_postings lp JOIN ledger_transactions t ON t.id = lp.transaction_id
             JOIN cash_articles a ON a.id = lp.article_id WHERE t.kind = 'payout'",
        )
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(article.as_deref(), Some("client_refunds"));
    }

    /// «кассир отменяет свою записанную сегодня оплату даже с прошлой датой операции» (`FinanceTest`): дата записи
    /// — момент книги, а не дата операции; на следующий день отменяет только управляющий финансами.
    #[tokio::test]
    async fn cashier_reverses_only_own_payment_recorded_today() {
        let p = PayFixture::new().await.unwrap();
        let mut cashier = p.f.ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        let yesterday = jiff::civil::date(2026, 10, 15);
        let ledger = PayFixture::ledger().unwrap();
        let id = p
            .attempt(async |tx| {
                pay(
                    &cashier,
                    tx,
                    &ledger,
                    None,
                    p.client,
                    &cash(p.cash, rub(10_000)),
                    yesterday,
                    None,
                )
                .await
            })
            .await
            .unwrap()
            .unwrap();
        let today = PayFixture::today();
        reverse_as(&p, &cashier, id, today).await.unwrap();
        let again = reverse_as(&p, &cashier, id, today).await.unwrap_err();
        assert_eq!(again.code(), "LEDGER_ALREADY_REVERSED");
        assert_eq!(p.advance().await.unwrap(), rub(0));

        let previous_day = p
            .pay_as(&cashier, None, p.client, cash(p.cash, rub(10_000)))
            .await
            .unwrap()
            .unwrap();
        let tomorrow = jiff::civil::date(2026, 10, 17);
        let error = reverse_as(&p, &cashier, previous_day, tomorrow)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        p.pay(None, cash(p.cash, rub(1_000)))
            .await
            .unwrap()
            .unwrap();
        let payout_id = payout_as(&p, &p.f.ctx, p.client, p.cash, rub(1_000))
            .await
            .unwrap();
        let error = reverse_as(&p, &cashier, payout_id, today)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        reverse_as(&p, &p.f.ctx, previous_day, tomorrow)
            .await
            .unwrap();
        let occurred_on: jiff_sqlx::Date = sqlx::query_scalar(
            "SELECT occurred_on FROM ledger_transactions WHERE reverses_id = $1",
        )
        .bind(previous_day)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(occurred_on.to_jiff(), tomorrow);
    }

    /// «отмена пополнения не позволяет увести потраченный аванс в минус» (`FinanceTest`), сторно выплаты и
    /// корректировки, отказы по виду операции и организации.
    #[tokio::test]
    async fn reversal_checks_kind_org_and_spent_advance() {
        let p = PayFixture::new().await.unwrap();
        let top_up = p
            .pay(None, cash(p.cash, rub(100_000)))
            .await
            .unwrap()
            .unwrap();
        let sale = p.sale(rub(80_000)).await.unwrap();
        p.pay(Some(sale), from_advance(rub(80_000)))
            .await
            .unwrap()
            .unwrap();
        let today = PayFixture::today();
        let error = reverse_as(&p, &p.f.ctx, top_up, today).await.unwrap_err();
        assert_eq!(error.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        assert_eq!(p.advance().await.unwrap(), rub(20_000));

        let payout_id = payout_as(&p, &p.f.ctx, p.client, p.cash, rub(20_000))
            .await
            .unwrap();
        reverse_as(&p, &p.f.ctx, payout_id, today).await.unwrap();
        assert_eq!(p.advance().await.unwrap(), rub(20_000));
        let sale_entry: LedgerTransactionId =
            sqlx::query_scalar("SELECT id FROM ledger_transactions WHERE kind = 'sale'")
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        let error = reverse_as(&p, &p.f.ctx, sale_entry, today)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "FINANCE_OPERATION_CANNOT_REVERSE");

        let (other, _) = p.f.other_org().await.unwrap();
        let error = reverse_as(&p, &other, top_up, today).await.unwrap_err();
        assert_eq!(error.code(), "LEDGER_TRANSACTION_NOT_FOUND");
        let error = reverse_as(&p, &p.f.ctx, LedgerTransactionId::generate(), today)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_TRANSACTION_NOT_FOUND");
    }

    /// «касса чужого филиала … недоступна для записи и отмены» (`FinanceTest`): оплату в кассу филиала без доступа
    /// не отменить даже с правом управляющего.
    #[tokio::test]
    async fn payment_to_other_branch_cash_is_not_reversed() {
        let p = PayFixture::new().await.unwrap();
        let branch = athletica_core::ids::BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
            .bind(branch)
            .bind(p.f.ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let north = p.cash_account(p.f.ctx.org_id, Some(branch)).await.unwrap();
        let sale = p.sale(rub(10_000)).await.unwrap();
        let payment = p
            .pay(Some(sale), cash(north, rub(10_000)))
            .await
            .unwrap()
            .unwrap();
        let mut restricted = p.f.ctx.clone();
        restricted.employee.is_owner = false;
        restricted
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanManageFinance);
        restricted.employee.available_branches =
            athletica_core::auth::BranchAccess::Selected(vec![p.f.branch_id]);
        let error = reverse_as(&p, &restricted, payment, PayFixture::today())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CASH_ACCOUNT_ACCESS_DENIED");
        assert_eq!(p.debt(sale).await.unwrap(), rub(0));
    }
}
