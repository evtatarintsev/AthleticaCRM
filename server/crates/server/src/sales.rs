//! Раздел 5 «Финансы», продажи — реализация `SalesApi` (аналог `salesApi` в `routes/FinanceRoutes.kt`).
//!
//! Создание — продажа `domain::sales::create` и, если передана оплата, `domain::client_payments::pay` датой продажи
//! в одной транзакции (`SaleActions.create`); возврат и отмена — `domain::sales`; оплата — клиент продажи
//! (`domain::sales::by_id`). Книга — на момент `Clock`; карточка — проекция `read::sales::detail` с «сегодня»
//! организации. Право на продажу без оплаты Kotlin не проверяет.

use std::sync::Arc;

use api::generated::models::{
    CancelSaleRequest, CreateSaleRequest, PaySaleRequest, PaymentInput, ReturnSaleRequest,
    SaleDetailResponse, SaleRequest,
};
use api::generated::sales::{SalesApi, sales_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::SaleItemKind;
use athletica_core::errors::AppError;
use axum::Router;
use domain::client_payments::{self, Payment};
use domain::ledger::Ledger;
use domain::sales::{self, SaleLine};

use crate::state::AppState;

/// Маршруты продаж над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    sales_routes(state.clone(), state.clone())
}

/// Оплата домена из ввода спеки [input].
pub fn payment(input: PaymentInput) -> Payment {
    Payment {
        cash: input
            .cash
            .into_iter()
            .map(|it| (it.cash_account_id, it.amount))
            .collect(),
        from_advance: input.from_advance,
    }
}

impl SalesApi for AppState {
    async fn cancel(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CancelSaleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        sales::cancel(&ctx, &mut tx, &ledger, body.sale_id, &body.reason).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateSaleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        let items: Vec<SaleLine> = body
            .items
            .into_iter()
            .map(|it| SaleLine {
                name: it.name,
                quantity: it.quantity,
                unit_price: it.unit_price,
            })
            .collect();
        sales::create(
            &ctx,
            &mut tx,
            &ledger,
            body.id,
            body.client_id,
            body.sold_on.0,
            &items,
            SaleItemKind::Service,
        )
        .await?;
        if let Some(input) = body.payment {
            client_payments::pay(
                &ctx,
                &mut tx,
                &ledger,
                Some(body.id),
                body.client_id,
                &payment(input),
                body.sold_on.0,
                None,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SaleRequest,
    ) -> Result<SaleDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        let detail = read::sales::detail(&ctx, &mut tx, body.sale_id, today).await?;
        tx.commit().await?;
        Ok(detail)
    }

    async fn pay(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: PaySaleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        let client_id = sales::by_id(&ctx, &mut tx, body.sale_id).await?.client_id;
        client_payments::pay(
            &ctx,
            &mut tx,
            &ledger,
            Some(body.sale_id),
            client_id,
            &payment(body.payment),
            body.occurred_on.0,
            body.comment,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn r#return(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ReturnSaleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        sales::return_sale(
            &ctx,
            &mut tx,
            &ledger,
            body.sale_id,
            body.amount,
            &body.reason,
            body.cash_account_id,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use api::generated::models::{CashPaymentInput, SaleItemInput};
    use athletica_core::enums::{LedgerKind, SalePaymentState};
    use athletica_core::ids::{BranchId, CashAccountId, ClientId, SaleId};
    use athletica_core::money::{Currency, Money};
    use athletica_core::permissions::UserPermission;
    use athletica_core::time::LocalDate;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use domain::testing::{FinanceFixture, MembershipFixture};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `SalesApi` по спеке.
    const OPERATIONS: [&str; 5] = [
        "/api/sales/cancel",
        "/api/sales/create",
        "/api/sales/detail",
        "/api/sales/pay",
        "/api/sales/return",
    ];

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let state = Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap());
        for path in OPERATIONS {
            let request = Request::builder()
                .method(Method::POST)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let response = crate::app(state.clone()).oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    /// Часы, стоящие на одном моменте.
    struct FixedClock(jiff::Timestamp);

    impl athletica_core::clock::Clock for FixedClock {
        fn now(&self) -> jiff::Timestamp {
            self.0
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Состояние сервера на базе фикстуры [p] с часами на полдень дня операций.
    fn state(p: &FinanceFixture) -> AppState {
        AppState {
            clock: Arc::new(FixedClock(
                MembershipFixture::noon(FinanceFixture::today()).unwrap(),
            )),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), p.f.db.pool.clone()).unwrap()
        }
    }

    fn cash_input(account: CashAccountId, amount: Money) -> PaymentInput {
        PaymentInput {
            cash: vec![CashPaymentInput {
                cash_account_id: account,
                amount,
            }],
            from_advance: None,
        }
    }

    fn create_request(client: ClientId, payment: Option<PaymentInput>) -> CreateSaleRequest {
        CreateSaleRequest {
            id: SaleId::generate(),
            client_id: client,
            sold_on: LocalDate(FinanceFixture::today()),
            items: vec![SaleItemInput {
                name: "Service".into(),
                quantity: 3,
                unit_price: rub(150_000),
            }],
            payment,
        }
    }

    async fn detail_of(
        state: &AppState,
        ctx: &EmployeeCtx,
        sale: SaleId,
    ) -> Result<SaleDetailResponse, AppError> {
        state
            .detail(&mut call(), ctx.clone(), SaleRequest { sale_id: sale })
            .await
    }

    /// Создание с оплатой, доплата, возврат с выплатой и отмена через обработчики; карточка — суммы, состояние
    /// оплаты, позиции, операции и признак отмены на примерах «продажа смешанная оплата …» (`FinanceTest`).
    #[tokio::test]
    async fn create_pay_return_cancel_and_detail() {
        let p = FinanceFixture::new().await.unwrap();
        let state = state(&p);
        let ctx = &p.f.ctx;
        let request = create_request(p.client, Some(cash_input(p.cash, rub(200_000))));
        let id = request.id;
        state
            .create(&mut call(), ctx.clone(), request)
            .await
            .unwrap();
        let detail = detail_of(&state, ctx, id).await.unwrap();
        assert_eq!(detail.client_id, p.client);
        assert_eq!(detail.total, rub(450_000));
        assert_eq!(detail.paid, rub(200_000));
        assert_eq!(detail.debt, rub(250_000));
        assert_eq!(detail.payment_state, SalePaymentState::Partial);
        assert_eq!(
            detail.performed_by.as_ref().map(|it| it.id.0),
            Some(ctx.employee.id.0)
        );
        let [item] = detail.items.as_slice() else {
            panic!("ожидалась одна позиция: {detail:?}");
        };
        assert_eq!(
            (item.quantity, item.unit_price, item.amount),
            (3, rub(150_000), rub(450_000))
        );
        let [payment] = detail.operations.as_slice() else {
            panic!("ожидалась одна оплата: {detail:?}");
        };
        assert_eq!(payment.kind, LedgerKind::Payment);
        assert_eq!(payment.amount, rub(200_000));
        assert_eq!(payment.cash.len(), 1);
        assert_eq!(payment.cash[0].amount, rub(200_000));
        assert!(payment.can_reverse && !payment.reversed);

        let pay = PaySaleRequest {
            sale_id: id,
            occurred_on: LocalDate(FinanceFixture::today()),
            payment: PaymentInput {
                cash: vec![CashPaymentInput {
                    cash_account_id: p.bank,
                    amount: rub(300_000),
                }],
                from_advance: None,
            },
            comment: Some("Доплата".into()),
        };
        state.pay(&mut call(), ctx.clone(), pay).await.unwrap();
        let detail = detail_of(&state, ctx, id).await.unwrap();
        assert_eq!((detail.paid, detail.debt), (rub(450_000), rub(0)));
        assert_eq!(detail.payment_state, SalePaymentState::Paid);
        assert_eq!(p.advance().await.unwrap(), rub(50_000));

        let refund = ReturnSaleRequest {
            sale_id: id,
            amount: rub(100_000),
            reason: "Return".into(),
            cash_account_id: Some(p.cash),
        };
        state
            .r#return(&mut call(), ctx.clone(), refund)
            .await
            .unwrap();
        let detail = detail_of(&state, ctx, id).await.unwrap();
        assert_eq!(detail.returned, rub(100_000));
        let kinds: Vec<LedgerKind> = detail.operations.iter().map(|it| it.kind).collect();
        assert_eq!(kinds.len(), 4);
        assert!(kinds.contains(&LedgerKind::SaleReturn) && kinds.contains(&LedgerKind::Payout));
        assert!(
            detail
                .operations
                .iter()
                .filter(|it| it.kind == LedgerKind::Payment)
                .all(|it| !it.can_reverse)
        );
        assert!(
            detail
                .operations
                .iter()
                .any(|it| it.kind == LedgerKind::Payout && it.can_reverse)
        );

        let cancel = CancelSaleRequest {
            sale_id: id,
            reason: " Ошибка ".into(),
        };
        state
            .cancel(&mut call(), ctx.clone(), cancel)
            .await
            .unwrap();
        let detail = detail_of(&state, ctx, id).await.unwrap();
        assert_eq!(detail.cancel_reason.as_deref(), Some("Ошибка"));
        assert_eq!(
            detail.cancelled_at.map(|it| it.0),
            Some(MembershipFixture::noon(FinanceFixture::today()).unwrap())
        );
        assert!(
            detail
                .operations
                .iter()
                .all(|it| it.reversed && !it.can_reverse)
        );
        assert_eq!(p.advance().await.unwrap(), rub(0));
        assert_eq!(p.cash_total().await.unwrap(), rub(0));
        let json = serde_json::to_value(&detail).unwrap();
        assert!(
            json["cancelledAt"].as_str().unwrap().ends_with('Z'),
            "{json}"
        );
    }

    /// Карточка видна только своей организации; операции с кассой недоступного филиала скрыты, а суммы
    /// остаются («касса чужого филиала скрыта во всех проекциях …», `FinanceTest`); кассир отменяет только свою
    /// сегодняшнюю оплату; оплата чужой продажи — `SALE_NOT_FOUND`.
    #[tokio::test]
    async fn detail_is_scoped_to_org_branch_and_permissions() {
        let p = FinanceFixture::new().await.unwrap();
        let state = state(&p);
        let ctx = &p.f.ctx;
        let branch = BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
            .bind(branch)
            .bind(ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let north = p.cash_account(ctx.org_id, Some(branch)).await.unwrap();
        let request = create_request(p.client, Some(cash_input(north, rub(100_000))));
        let id = request.id;
        state
            .create(&mut call(), ctx.clone(), request)
            .await
            .unwrap();

        let mut restricted = ctx.clone();
        restricted.employee.is_owner = false;
        restricted
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanManageFinance);
        restricted.employee.available_branches =
            athletica_core::auth::BranchAccess::Selected(vec![p.f.branch_id]);
        sqlx::query(
            "UPDATE employees SET is_owner = false, all_branches_access = false WHERE id = $1",
        )
        .bind(ctx.employee.id)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)")
            .bind(ctx.employee.id)
            .bind(p.f.branch_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let detail = detail_of(&state, &restricted, id).await.unwrap();
        assert!(detail.operations.is_empty());
        assert_eq!(detail.paid, rub(100_000));

        let mut cashier = ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        let own = create_request(p.client, Some(cash_input(p.cash, rub(100_000))));
        let own_id = own.id;
        state
            .create(&mut call(), cashier.clone(), own)
            .await
            .unwrap();
        let detail = detail_of(&state, &cashier, own_id).await.unwrap();
        assert!(detail.operations.iter().all(|it| it.can_reverse));
        let mut viewer = cashier.clone();
        viewer.employee.permissions.granted.clear();
        let detail = detail_of(&state, &viewer, own_id).await.unwrap();
        assert!(detail.operations.iter().all(|it| !it.can_reverse));

        let (other, _) = p.f.other_org().await.unwrap();
        let error = detail_of(&state, &other, id).await.unwrap_err();
        assert_eq!(error.code(), "SALE_NOT_FOUND");
        let pay = PaySaleRequest {
            sale_id: id,
            occurred_on: LocalDate(FinanceFixture::today()),
            payment: cash_input(p.cash, rub(100)),
            comment: None,
        };
        let error = state
            .pay(&mut call(), other.clone(), pay)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SALE_NOT_FOUND");
        let foreign = create_request(p.client, None);
        let error = state.create(&mut call(), other, foreign).await.unwrap_err();
        assert_eq!(error.code(), "SALE_CLIENT_NOT_ACTIVE");
    }

    /// Отказ оплаты при создании откатывает и продажу: `SaleActions.create` — одна транзакция.
    #[tokio::test]
    async fn rejected_payment_rolls_back_sale() {
        let p = FinanceFixture::new().await.unwrap();
        let state = state(&p);
        let request = create_request(
            p.client,
            Some(cash_input(CashAccountId::generate(), rub(100))),
        );
        let id = request.id;
        let error = state
            .create(&mut call(), p.f.ctx.clone(), request)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CASH_ACCOUNT_NOT_FOUND");
        let error = detail_of(&state, &p.f.ctx, id).await.unwrap_err();
        assert_eq!(error.code(), "SALE_NOT_FOUND");
    }
}
