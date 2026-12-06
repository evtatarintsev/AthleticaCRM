//! Платежи клиентов — аналог `usecases/finance/ClientPayments`: корректировка аванса (импорт клиентов) и оплата
//! (выдача абонемента с оплатой). Выплата и отмена операций переводятся с продажами и финансами (задачи 9.1c, 9.2).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{CashAccountId, ClientId, LedgerTransactionId, SaleId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
use i18n::finance::FINANCE_ACCESS_DENIED;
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
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanAcceptPayments),
        "PERMISSION_DENIED",
        FINANCE_ACCESS_DENIED.get(ctx.lang)
    );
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

    /// Оплата: касса «Cash» и банк «Bank» организации фикстуры, системная статья поступлений и клиент.
    struct PayFixture {
        f: crate::testing::MembershipFixture,
        cash: CashAccountId,
        bank: CashAccountId,
        client: ClientId,
    }

    /// День операций тестов оплаты.
    fn today() -> jiff::civil::Date {
        jiff::civil::date(2026, 10, 16)
    }

    impl PayFixture {
        async fn new() -> Self {
            let f = crate::testing::MembershipFixture::new().await.unwrap();
            let cash = Self::cash_account(&f, f.ctx.org_id, None).await;
            let bank = Self::cash_account(&f, f.ctx.org_id, None).await;
            sqlx::query(
                "INSERT INTO cash_articles (org_id, name, direction, system_code)
                 VALUES ($1, 'Поступления от клиентов', 'income', 'client_receipts')",
            )
            .bind(f.ctx.org_id)
            .execute(&f.db.pool)
            .await
            .unwrap();
            let client = f.client().await.unwrap();
            Self {
                f,
                cash,
                bank,
                client,
            }
        }

        /// Касса организации [org] в филиале [branch] (`None` — общая).
        async fn cash_account(
            f: &crate::testing::MembershipFixture,
            org: athletica_core::ids::OrgId,
            branch: Option<athletica_core::ids::BranchId>,
        ) -> CashAccountId {
            let id = CashAccountId::generate();
            sqlx::query(
                "INSERT INTO cash_accounts (id, org_id, name, kind, branch_id) VALUES ($1, $2, $3, 'cash', $4)",
            )
            .bind(id)
            .bind(org)
            .bind(id.to_string())
            .bind(branch)
            .execute(&f.db.pool)
            .await
            .unwrap();
            id
        }

        fn ledger() -> Ledger {
            Ledger::new(crate::testing::MembershipFixture::noon(today()).unwrap())
        }

        /// Продажа услуги клиенту фикстуры на [amount].
        async fn sale(&self, amount: Money) -> SaleId {
            let id = SaleId::generate();
            let mut tx = self.f.db.pool.begin().await.unwrap();
            let line = crate::sales::SaleLine {
                name: "Service".into(),
                quantity: 1,
                unit_price: amount,
            };
            crate::sales::create(
                &self.f.ctx,
                &mut tx,
                &Self::ledger(),
                id,
                self.client,
                today(),
                &[line],
                athletica_core::enums::SaleItemKind::Service,
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
            id
        }

        /// Оплата [payment] клиента [client] по продаже [sale] сотрудником [ctx]; фиксируется только при успехе.
        async fn pay_as(
            &self,
            ctx: &EmployeeCtx,
            sale: Option<SaleId>,
            client: ClientId,
            payment: Payment,
        ) -> Result<LedgerTransactionId, AppError> {
            let mut tx = self.f.db.pool.begin().await.unwrap();
            let result = pay(
                ctx,
                &mut tx,
                &Self::ledger(),
                sale,
                client,
                &payment,
                today(),
                None,
            )
            .await;
            if result.is_ok() {
                tx.commit().await.unwrap();
            }
            result
        }

        async fn pay(
            &self,
            sale: Option<SaleId>,
            payment: Payment,
        ) -> Result<LedgerTransactionId, AppError> {
            self.pay_as(&self.f.ctx, sale, self.client, payment).await
        }

        /// Аванс клиента фикстуры (видимый остаток со знаком «клиенту должны»).
        async fn advance(&self) -> Money {
            let mut tx = self.f.db.pool.begin().await.unwrap();
            let ledger = Self::ledger();
            let account = ledger
                .account(&self.f.ctx, &mut tx, LedgerOwner::Advance(self.client))
                .await
                .unwrap();
            -ledger.balance(&self.f.ctx, &mut tx, account).await.unwrap()
        }

        /// Долг клиента фикстуры по продаже [sale].
        async fn debt(&self, sale: SaleId) -> Money {
            let mut tx = self.f.db.pool.begin().await.unwrap();
            let ledger = Self::ledger();
            let owner = LedgerOwner::Receivable {
                sale_id: sale,
                client_id: self.client,
            };
            let account = ledger.account(&self.f.ctx, &mut tx, owner).await.unwrap();
            ledger.balance(&self.f.ctx, &mut tx, account).await.unwrap()
        }
    }

    fn cash(account: CashAccountId, amount: Money) -> Payment {
        Payment {
            cash: vec![(account, amount)],
            from_advance: None,
        }
    }

    fn from_advance(amount: Money) -> Payment {
        Payment {
            cash: Vec::new(),
            from_advance: Some(amount),
        }
    }

    /// «продажа смешанная оплата переплата и история», «пополнение аванса оплата с аванса»,
    /// «переплата с частью аванса сохраняет исходную часть оплаты» (`FinanceTest`).
    #[tokio::test]
    async fn mixed_payment_overpays_into_advance_and_advance_pays_debt() {
        let p = PayFixture::new().await;
        let first = p.sale(rub(450_000)).await;
        let payment = Payment {
            cash: vec![(p.cash, rub(200_000)), (p.bank, rub(300_000))],
            from_advance: None,
        };
        p.pay(Some(first), payment).await.unwrap();
        assert_eq!(p.debt(first).await, rub(0));
        assert_eq!(p.advance().await, rub(50_000));

        let second = p.sale(rub(80_000)).await;
        p.pay(Some(second), from_advance(rub(50_000)))
            .await
            .unwrap();
        assert_eq!(p.debt(second).await, rub(30_000));
        assert_eq!(p.advance().await, rub(0));

        p.pay(None, cash(p.cash, rub(100_000))).await.unwrap();
        let mixed = Payment {
            cash: vec![(p.cash, rub(10_000))],
            from_advance: Some(rub(30_000)),
        };
        p.pay(Some(second), mixed).await.unwrap();
        assert_eq!(p.debt(second).await, rub(0));
        assert_eq!(p.advance().await, rub(80_000));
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
        let p = PayFixture::new().await;
        let sale = p.sale(rub(80_000)).await;
        let other_client = p.f.client().await.unwrap();
        let archived = PayFixture::cash_account(&p.f, p.f.ctx.org_id, None).await;
        sqlx::query("UPDATE cash_accounts SET archived = true WHERE id = $1")
            .bind(archived)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign = PayFixture::cash_account(&p.f, other.org_id, None).await;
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
                .unwrap_err();
            assert_eq!(error.code(), code, "{payment:?}");
        }
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM ledger_transactions WHERE kind = 'payment'")
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
        assert_eq!(p.debt(sale).await, rub(80_000));
    }

    /// Отменённая продажа и касса чужого филиала не принимают оплату; без системной статьи — `CASH_ARTICLE_NOT_FOUND`.
    #[tokio::test]
    async fn cancelled_sale_other_branch_cash_and_missing_article_are_rejected() {
        let p = PayFixture::new().await;
        let sale = p.sale(rub(80_000)).await;
        sqlx::query("UPDATE sales SET cancelled_at = '2026-10-16T10:00:00Z', cancelled_by = $2, cancel_reason = 'x' WHERE id = $1")
            .bind(sale)
            .bind(p.f.ctx.employee.id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let error = p.pay(Some(sale), cash(p.cash, rub(100))).await.unwrap_err();
        assert_eq!(error.code(), "SALE_CANCELLED");

        let branch = athletica_core::ids::BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Другой')")
            .bind(branch)
            .bind(p.f.ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let other_branch = PayFixture::cash_account(&p.f, p.f.ctx.org_id, Some(branch)).await;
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
            .unwrap_err();
        assert_eq!(error.code(), "CASH_ACCOUNT_ACCESS_DENIED");

        sqlx::query("DELETE FROM cash_articles WHERE org_id = $1")
            .bind(p.f.ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let error = p.pay(None, cash(p.cash, rub(100))).await.unwrap_err();
        assert_eq!(error.code(), "CASH_ARTICLE_NOT_FOUND");
    }

    /// «две одновременные оплаты с аванса не списывают больше остатка» (`FinanceTest`): блокировка счетов
    /// упорядочивает оплаты, вторая видит потраченный аванс.
    #[tokio::test]
    async fn concurrent_advance_payments_do_not_overspend() {
        let p = PayFixture::new().await;
        p.pay(None, cash(p.cash, rub(100_000))).await.unwrap();
        let first = p.sale(rub(80_000)).await;
        let second = p.sale(rub(80_000)).await;
        let (a, b) = tokio::join!(
            p.pay(Some(first), from_advance(rub(80_000))),
            p.pay(Some(second), from_advance(rub(80_000))),
        );
        let results = [a, b];
        assert_eq!(results.iter().filter(|it| it.is_ok()).count(), 1);
        let failed = results.into_iter().find_map(Result::err).unwrap();
        assert_eq!(failed.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        assert_eq!(p.advance().await, rub(20_000));
    }
}
