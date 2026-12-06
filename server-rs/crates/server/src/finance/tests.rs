//! Тесты `FinanceApi` и проекций `read::finance` на примерах `FinanceTest`, `FinanceRoutesTest` и сценариев
//! `e2e/scenarios/money` (M20, M21).

use api::generated::models::{CashPaymentInput, CreateSaleRequest, PaymentInput, SaleItemInput};
use api::generated::sales::SalesApi;
use athletica_core::enums::LedgerKind;
use athletica_core::ids::{
    BranchId, CashAccountId, CashArticleId, ClientId, EmployeeId, SaleId, UserId,
};
use athletica_core::money::{Currency, Money};
use athletica_core::permissions::UserPermission;
use athletica_core::time::LocalDate;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use domain::ledger::{LedgerOwner, RecordDetails, entries};
use domain::testing::{FinanceFixture, MembershipFixture};
use jiff::civil::date;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use super::*;
use crate::config::Config;

/// Все операции `FinanceApi` по спеке.
const OPERATIONS: [&str; 14] = [
    "/api/finance/advance/adjust",
    "/api/finance/advance/payout",
    "/api/finance/advance/top-up",
    "/api/finance/cash-flow",
    "/api/finance/cash-flow/export",
    "/api/finance/client-ledger",
    "/api/finance/client-payment-options",
    "/api/finance/expense",
    "/api/finance/income",
    "/api/finance/journal",
    "/api/finance/journal/export",
    "/api/finance/operations/reverse",
    "/api/finance/payments/reverse",
    "/api/finance/transfer",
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

/// Состояние сервера на базе фикстуры [p] с часами на полдень дня [day].
fn state_at(p: &FinanceFixture, day: Date) -> AppState {
    AppState {
        clock: Arc::new(FixedClock(MembershipFixture::noon(day).unwrap())),
        ..AppState::new(&Config::from_lookup(|_| None).unwrap(), p.f.db.pool.clone()).unwrap()
    }
}

/// Состояние сервера с часами на полдень дня операций фикстуры.
fn state(p: &FinanceFixture) -> AppState {
    state_at(p, FinanceFixture::today())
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

/// Запрос журнала за период [from]..[to] со значениями по умолчанию спеки.
fn journal_request(from: Date, to: Date) -> CashJournalRequest {
    serde_json::from_value(json!({"from": from.to_string(), "to": to.to_string()})).unwrap()
}

/// Запрос ДДС за период [from]..[to] по кассам [cash].
fn cash_flow_request(from: Date, to: Date, cash: Vec<CashAccountId>) -> CashFlowReportRequest {
    CashFlowReportRequest {
        from: LocalDate(from),
        to: LocalDate(to),
        cash_account_ids: cash,
    }
}

fn operation(
    cash: CashAccountId,
    article: CashArticleId,
    amount: Money,
    day: Date,
) -> CashOperationRequest {
    CashOperationRequest {
        cash_account_id: cash,
        article_id: article,
        amount,
        occurred_on: LocalDate(day),
        counterparty_employee_id: None,
        counterparty_text: None,
        comment: None,
    }
}

fn transfer_request(
    from: CashAccountId,
    to: CashAccountId,
    amount: Money,
    day: Date,
) -> TransferCashRequest {
    TransferCashRequest {
        from_cash_account_id: from,
        to_cash_account_id: to,
        amount,
        occurred_on: LocalDate(day),
        comment: None,
    }
}

fn top_up(client: ClientId, cash: CashAccountId, amount: Money) -> TopUpAdvanceRequest {
    TopUpAdvanceRequest {
        client_id: client,
        occurred_on: LocalDate(FinanceFixture::today()),
        payment: cash_input(cash, amount),
        comment: None,
    }
}

/// Продажа услуги на [amount] клиенту [client] датой [day] с необязательной оплатой [payment].
fn sale_request(
    client: ClientId,
    amount: Money,
    day: Date,
    payment: Option<PaymentInput>,
) -> CreateSaleRequest {
    CreateSaleRequest {
        id: SaleId::generate(),
        client_id: client,
        sold_on: LocalDate(day),
        items: vec![SaleItemInput {
            name: "Разовое занятие".into(),
            quantity: 1,
            unit_price: amount,
        }],
        payment,
    }
}

/// Сотрудник [ctx] без владения и всех прав, кроме [permissions].
fn with_only(ctx: &EmployeeCtx, permissions: &[UserPermission]) -> EmployeeCtx {
    let mut restricted = ctx.clone();
    restricted.employee.is_owner = false;
    restricted.employee.permissions.granted = permissions.iter().copied().collect();
    restricted
}

/// Другой сотрудник [name] организации фикстуры (не владелец, все филиалы) с правами [permissions].
async fn other_employee(
    p: &FinanceFixture,
    name: &str,
    permissions: &[UserPermission],
) -> EmployeeCtx {
    let mut ctx = with_only(&p.f.ctx, permissions);
    ctx.user_id = UserId::generate();
    ctx.employee.id = EmployeeId::generate();
    ctx.employee.name = name.into();
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
        .bind(ctx.user_id)
        .bind(ctx.user_id.to_string())
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    p.f.db.insert_employee(&ctx).await.unwrap();
    ctx
}

/// Последняя по времени записи транзакция вида [kind] организации фикстуры.
async fn last_transaction(
    p: &FinanceFixture,
    kind: &str,
) -> athletica_core::ids::LedgerTransactionId {
    sqlx::query_scalar(
        "SELECT id FROM ledger_transactions WHERE org_id = $1 AND kind = $2 ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .bind(p.f.ctx.org_id)
    .bind(kind)
    .fetch_one(&p.f.db.pool)
    .await
    .unwrap()
}

/// Команды раздела проходят через обработчики: пополнение, выплата, корректировка, приход, расход, перевод и
/// сторно выплаты и расхода видны в лицевом счёте и журнале.
#[tokio::test]
async fn commands_move_money_and_show_in_ledger_and_journal() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    state
        .advance_top_up(
            &mut call(),
            ctx.clone(),
            top_up(p.client, p.cash, rub(100_000)),
        )
        .await
        .unwrap();
    let payout = PayoutAdvanceRequest {
        client_id: p.client,
        cash_account_id: p.cash,
        amount: rub(30_000),
        occurred_on: LocalDate(today),
        comment: Some("Возврат".into()),
    };
    state
        .advance_payout(&mut call(), ctx.clone(), payout)
        .await
        .unwrap();
    let adjust = AdjustAdvanceRequest {
        client_id: p.client,
        amount: rub(-20_000),
        comment: "Old debt".into(),
    };
    state
        .advance_adjust(&mut call(), ctx.clone(), adjust)
        .await
        .unwrap();
    let ledger = state
        .client_ledger(
            &mut call(),
            ctx.clone(),
            ClientLedgerRequest {
                client_id: p.client,
            },
        )
        .await
        .unwrap();
    assert_eq!(ledger.balance, rub(50_000));
    assert_eq!(
        ledger.entries.iter().map(|it| it.kind).collect::<Vec<_>>(),
        vec![
            LedgerKind::Adjustment,
            LedgerKind::Payout,
            LedgerKind::Payment
        ]
    );

    let mut income = operation(p.cash, p.other_income, rub(50_000), today);
    income.counterparty_text = Some("  Арендатор  ".into());
    state
        .income(&mut call(), ctx.clone(), income)
        .await
        .unwrap();
    state
        .expense(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.rent, rub(30_000), today),
        )
        .await
        .unwrap();
    state
        .transfer(
            &mut call(),
            ctx.clone(),
            transfer_request(p.cash, p.bank, rub(10_000), today),
        )
        .await
        .unwrap();
    let expense = last_transaction(&p, "expense").await;
    let reverse = ReverseTransactionRequest {
        transaction_id: expense,
        reason: "Дубль".into(),
    };
    state
        .operations_reverse(&mut call(), ctx.clone(), reverse)
        .await
        .unwrap();
    let payout = last_transaction(&p, "payout").await;
    let reverse = ReverseTransactionRequest {
        transaction_id: payout,
        reason: "Ошибка".into(),
    };
    let error = state
        .operations_reverse(&mut call(), ctx.clone(), reverse.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FINANCE_OPERATION_CANNOT_REVERSE");
    state
        .payments_reverse(&mut call(), ctx.clone(), reverse)
        .await
        .unwrap();

    let journal = state
        .journal(&mut call(), ctx.clone(), journal_request(today, today))
        .await
        .unwrap();
    assert_eq!(journal.count, 5);
    assert_eq!(journal.receipts, rub(150_000));
    assert_eq!(journal.expenses, rub(0));
    let by_kind = |kind| journal.entries.iter().find(|it| it.kind == kind).unwrap();
    assert!(by_kind(LedgerKind::Expense).reversed);
    assert_eq!(
        by_kind(LedgerKind::Expense).reversal_reason.as_deref(),
        Some("Дубль")
    );
    assert_eq!(
        by_kind(LedgerKind::Expense)
            .reversed_by
            .as_ref()
            .unwrap()
            .name,
        ctx.employee.name
    );
    assert!(!by_kind(LedgerKind::Expense).can_reverse);
    assert!(by_kind(LedgerKind::Payout).reversed);
    assert_eq!(
        by_kind(LedgerKind::Income).counterparty.as_deref(),
        Some("Арендатор")
    );
    assert!(by_kind(LedgerKind::Income).can_reverse);
    let transfer = by_kind(LedgerKind::Transfer);
    assert_eq!(transfer.cash_account_id, p.bank);
    assert_eq!(transfer.counter_cash_account_id, Some(p.cash));
    assert_eq!(by_kind(LedgerKind::Payment).client_id, Some(p.client));
    assert_eq!(
        by_kind(LedgerKind::Payment).client_name.as_deref(),
        Some("Иван")
    );
}

/// Смешанная оплата с переплатой: история от новых к старым с балансом после операции («продажа смешанная оплата
/// переплата и история»), продажи с долгом.
#[tokio::test]
async fn client_ledger_history_balance_after_and_debts() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let sale = p.sale(rub(450_000)).await.unwrap();
    let payment = PaymentInput {
        cash: vec![
            CashPaymentInput {
                cash_account_id: p.cash,
                amount: rub(200_000),
            },
            CashPaymentInput {
                cash_account_id: p.bank,
                amount: rub(300_000),
            },
        ],
        from_advance: None,
    };
    p.pay(Some(sale), crate::sales::payment(payment))
        .await
        .unwrap()
        .unwrap();
    let unpaid = p.sale(rub(100_000)).await.unwrap();
    let ledger = state
        .client_ledger(
            &mut call(),
            ctx.clone(),
            ClientLedgerRequest {
                client_id: p.client,
            },
        )
        .await
        .unwrap();
    assert_eq!(ledger.balance, rub(-50_000));
    assert_eq!(ledger.advance, rub(50_000));
    assert_eq!(ledger.debt, rub(100_000));
    assert_eq!(
        ledger
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        vec![rub(-100_000), rub(500_000), rub(-450_000)]
    );
    assert_eq!(
        ledger
            .entries
            .iter()
            .map(|it| it.balance_after)
            .collect::<Vec<_>>(),
        vec![rub(-50_000), rub(50_000), rub(-450_000)]
    );
    assert_eq!(ledger.sales_with_debt.len(), 1);
    assert_eq!(ledger.sales_with_debt[0].sale_id, unpaid);
    assert_eq!(ledger.sales_with_debt[0].debt, rub(100_000));
    assert_eq!(
        ledger.entries[1].performed_by.as_ref().unwrap().name,
        ctx.employee.name
    );
}

/// Оплата с аванса — операция без изменения баланса; корректировка в минус («пополнение аванса оплата с аванса и
/// корректировка в минус»).
#[tokio::test]
async fn advance_payment_and_negative_adjustment() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    state
        .advance_top_up(
            &mut call(),
            ctx.clone(),
            top_up(p.client, p.cash, rub(100_000)),
        )
        .await
        .unwrap();
    let sale = p.sale(rub(80_000)).await.unwrap();
    p.pay(Some(sale), domain::testing::advance_payment(rub(80_000)))
        .await
        .unwrap()
        .unwrap();
    let request = ClientLedgerRequest {
        client_id: p.client,
    };
    let ledger = state
        .client_ledger(&mut call(), ctx.clone(), request.clone())
        .await
        .unwrap();
    assert_eq!(ledger.advance, rub(20_000));
    assert_eq!(ledger.entries[0].amount, rub(0));
    assert_eq!(ledger.entries[0].from_advance, rub(80_000));
    let adjust = AdjustAdvanceRequest {
        client_id: p.client,
        amount: rub(-50_000),
        comment: "Old debt".into(),
    };
    state
        .advance_adjust(&mut call(), ctx.clone(), adjust)
        .await
        .unwrap();
    let ledger = state
        .client_ledger(&mut call(), ctx.clone(), request)
        .await
        .unwrap();
    assert_eq!(ledger.balance, rub(-30_000));
}

/// История — только с правом на баланс клиента, блок оплаты кассира — без истории; клиент другой организации и
/// архивный клиент при корректировке — ошибки клиента.
#[tokio::test]
async fn ledger_permissions_and_org_scope() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let cashier = with_only(ctx, &[UserPermission::CanAcceptPayments]);
    state
        .advance_top_up(
            &mut call(),
            cashier.clone(),
            top_up(p.client, p.cash, rub(10_000)),
        )
        .await
        .unwrap();
    let request = ClientLedgerRequest {
        client_id: p.client,
    };
    let options = state
        .client_payment_options(&mut call(), cashier.clone(), request.clone())
        .await
        .unwrap();
    assert!(options.entries.is_empty());
    assert_eq!(options.advance, rub(10_000));
    let error = state
        .client_ledger(&mut call(), cashier.clone(), request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    let viewer = with_only(ctx, &[UserPermission::CanViewClientBalance]);
    let error = state
        .client_payment_options(&mut call(), viewer.clone(), request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    assert_eq!(
        state
            .client_ledger(&mut call(), viewer, request)
            .await
            .unwrap()
            .entries
            .len(),
        1
    );

    let (other, _) = p.f.other_org().await.unwrap();
    let foreign = p.f.client_of(&other).await.unwrap();
    let foreign_request = ClientLedgerRequest { client_id: foreign };
    let error = state
        .client_ledger(&mut call(), ctx.clone(), foreign_request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CLIENT_NOT_FOUND");
    let error = state
        .client_payment_options(&mut call(), ctx.clone(), foreign_request)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CLIENT_NOT_FOUND");
    let error = state
        .client_ledger(
            &mut call(),
            other.clone(),
            ClientLedgerRequest {
                client_id: p.client,
            },
        )
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CLIENT_NOT_FOUND");
    let adjust = AdjustAdvanceRequest {
        client_id: foreign,
        amount: rub(100),
        comment: "x".into(),
    };
    let error = state
        .advance_adjust(&mut call(), ctx.clone(), adjust)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "CLIENT_NOT_FOUND");
    let top_up_foreign = top_up(foreign, p.cash, rub(100));
    assert!(
        state
            .advance_top_up(&mut call(), ctx.clone(), top_up_foreign)
            .await
            .is_err()
    );
}

/// Журнал и ДДС сходятся; сторно расхода в следующем месяце не переписывает октябрь, а уменьшает расходы ноября
/// («расход перевод журнал и ДДС сходятся включая сторно в другом месяце»).
#[tokio::test]
async fn journal_and_cash_flow_agree_with_reversal_in_another_month() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let safe = p.cash_account(ctx.org_id, None).await.unwrap();
    let ledger = FinanceFixture::ledger().unwrap();
    p.attempt(async |tx| {
        let cash = ledger.account(ctx, tx, LedgerOwner::Cash(safe)).await?;
        let opening = ledger.account(ctx, tx, LedgerOwner::Opening).await?;
        let entry = entries::cash(
            ctx,
            LedgerKind::Opening,
            cash,
            opening,
            rub(1_000_000),
            None,
        )?;
        ledger
            .record(ctx, tx, &entry, date(2026, 10, 1), RecordDetails::default())
            .await
    })
    .await
    .unwrap()
    .unwrap();
    state
        .expense(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.rent, rub(300_000), today),
        )
        .await
        .unwrap();
    state
        .transfer(
            &mut call(),
            ctx.clone(),
            transfer_request(p.cash, p.bank, rub(200_000), today),
        )
        .await
        .unwrap();
    let october = journal_request(date(2026, 10, 1), date(2026, 10, 31));
    let journal = state
        .journal(&mut call(), ctx.clone(), october.clone())
        .await
        .unwrap();
    assert_eq!(journal.count, 3);
    assert_eq!(journal.expenses, rub(300_000));
    assert_eq!(journal.receipts, rub(0));
    let october_flow = cash_flow_request(date(2026, 10, 1), date(2026, 10, 31), Vec::new());
    let report = state
        .cash_flow(&mut call(), ctx.clone(), october_flow.clone())
        .await
        .unwrap();
    assert_eq!(report.closing, rub(700_000));
    assert_eq!(report.expenses, rub(300_000));
    assert_eq!(
        report
            .rows
            .iter()
            .find(|it| it.kind == "opening")
            .unwrap()
            .total,
        rub(1_000_000)
    );

    let november = state_at(&p, date(2026, 11, 1));
    let expense = last_transaction(&p, "expense").await;
    let reverse = ReverseTransactionRequest {
        transaction_id: expense,
        reason: "Duplicate".into(),
    };
    november
        .operations_reverse(&mut call(), ctx.clone(), reverse)
        .await
        .unwrap();
    let historical = state
        .cash_flow(&mut call(), ctx.clone(), october_flow)
        .await
        .unwrap();
    assert_eq!(historical.closing, report.closing);
    let next = cash_flow_request(date(2026, 11, 1), date(2026, 11, 30), Vec::new());
    let next = state
        .cash_flow(&mut call(), ctx.clone(), next)
        .await
        .unwrap();
    assert_eq!(next.opening, rub(700_000));
    assert_eq!(next.closing, rub(1_000_000));
    assert_eq!(next.expenses, rub(-300_000));
    let updated = state
        .journal(&mut call(), ctx.clone(), october.clone())
        .await
        .unwrap();
    assert_eq!(updated.expenses, rub(0));
    assert_eq!(updated.entries.iter().filter(|it| it.reversed).count(), 1);
    let mut active = october;
    active.include_reversed = false;
    let active = state
        .journal(&mut call(), ctx.clone(), active)
        .await
        .unwrap();
    assert_eq!(active.count, 2);
    assert!(active.entries.iter().all(|it| !it.reversed));
}

/// ДДС: группа статей без двойного счёта итогов, нулевые месяцы, перевод одной выбранной кассы — строкой
/// «transfer»; журнал по статье с первой страницей («ДДС группирует статьи и месяцы …»).
#[tokio::test]
async fn cash_flow_groups_articles_and_months() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let group = p.article(ctx.org_id, "Space", "expense").await.unwrap();
    let article = p.article(ctx.org_id, "Rent", "expense").await.unwrap();
    sqlx::query("UPDATE cash_articles SET is_group = true WHERE id = $1")
        .bind(group)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE cash_articles SET parent_id = $1 WHERE id = $2")
        .bind(group)
        .bind(article)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    state
        .expense(
            &mut call(),
            ctx.clone(),
            operation(p.cash, article, rub(10_000), today),
        )
        .await
        .unwrap();
    state
        .transfer(
            &mut call(),
            ctx.clone(),
            transfer_request(p.cash, p.bank, rub(20_000), today),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE cash_articles SET archived = true WHERE id = $1")
        .bind(article)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    let request = cash_flow_request(date(2026, 9, 15), date(2026, 11, 5), vec![p.cash]);
    let report = state
        .cash_flow(&mut call(), ctx.clone(), request)
        .await
        .unwrap();
    assert_eq!(report.months, ["2026-09", "2026-10", "2026-11"]);
    let group_row = report.rows.iter().find(|it| it.kind == "group").unwrap();
    assert_eq!(group_row.total, rub(10_000));
    assert_eq!(group_row.name, "Space");
    let rent = report
        .rows
        .iter()
        .find(|it| it.article_id == Some(article))
        .unwrap();
    assert_eq!(rent.amounts, [rub(0), rub(10_000), rub(0)]);
    assert_eq!(rent.parent_name.as_deref(), Some("Space"));
    assert_eq!(report.expenses, rub(10_000));
    let transfer = report.rows.iter().find(|it| it.kind == "transfer").unwrap();
    assert_eq!(transfer.total, rub(-20_000));
    assert_eq!(transfer.name, "transfer");
    assert_eq!(report.closing, rub(-30_000));
    assert_eq!(
        report
            .rows
            .iter()
            .map(|it| it.kind.as_str())
            .collect::<Vec<_>>(),
        ["transfer", "group", "article"]
    );

    let both = cash_flow_request(today, today, Vec::new());
    let both = state
        .cash_flow(&mut call(), ctx.clone(), both)
        .await
        .unwrap();
    assert!(both.rows.iter().all(|it| it.kind != "transfer"));
    assert_eq!(both.closing, rub(-10_000));

    let mut journal = journal_request(today, today);
    journal.article_ids = vec![article];
    journal.limit = 1;
    let journal = state
        .journal(&mut call(), ctx.clone(), journal)
        .await
        .unwrap();
    assert_eq!(journal.count, 1);
    assert_eq!(journal.expenses, rub(10_000));
}

/// Фильтры журнала (кассы, статьи, виды, клиент, автор), порядок от новых к старым, страница и её границы.
#[tokio::test]
async fn journal_filters_order_and_pagination() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let yesterday = date(2026, 10, 15);
    let cashier = other_employee(&p, "Кассир", &[UserPermission::CanAcceptPayments]).await;
    let other_client = p.f.client().await.unwrap();
    state
        .advance_top_up(
            &mut call(),
            cashier.clone(),
            top_up(other_client, p.bank, rub(5_000)),
        )
        .await
        .unwrap();
    state
        .income(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.other_income, rub(1_000), yesterday),
        )
        .await
        .unwrap();
    state
        .expense(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.rent, rub(2_000), today),
        )
        .await
        .unwrap();
    state
        .advance_top_up(
            &mut call(),
            ctx.clone(),
            top_up(p.client, p.cash, rub(3_000)),
        )
        .await
        .unwrap();

    let all = journal_request(yesterday, today);
    let page = state
        .journal(&mut call(), ctx.clone(), all.clone())
        .await
        .unwrap();
    assert_eq!(page.count, 4);
    assert_eq!(
        page.entries.iter().map(|it| it.amount).collect::<Vec<_>>(),
        [rub(3_000), rub(-2_000), rub(5_000), rub(1_000)]
    );
    assert_eq!(page.receipts, rub(9_000));
    assert_eq!(page.expenses, rub(2_000));

    let filtered = |change: &dyn Fn(&mut CashJournalRequest)| {
        let mut request = all.clone();
        change(&mut request);
        let state = &state;
        let ctx = ctx.clone();
        async move { state.journal(&mut call(), ctx, request).await.unwrap() }
    };
    let by_cash = filtered(&|it| it.cash_account_ids = vec![p.bank]).await;
    assert_eq!(by_cash.count, 1);
    assert_eq!(by_cash.entries[0].cash_account_id, p.bank);
    let by_article = filtered(&|it| it.article_ids = vec![p.rent]).await;
    assert_eq!(
        by_article
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        [rub(-2_000)]
    );
    let by_kind = filtered(&|it| it.kinds = vec![LedgerKind::Payment, LedgerKind::Income]).await;
    assert_eq!(by_kind.count, 3);
    let by_client = filtered(&|it| it.client_id = Some(other_client)).await;
    assert_eq!(
        by_client
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        [rub(5_000)]
    );
    let by_author = filtered(&|it| it.employee_id = Some(ctx.employee.id)).await;
    assert_eq!(by_author.count, 3);
    let by_cashier = filtered(&|it| it.employee_id = Some(cashier.employee.id)).await;
    assert_eq!(
        by_cashier
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        [rub(5_000)]
    );
    assert_eq!(
        by_cashier.entries[0].performed_by.as_ref().unwrap().name,
        "Кассир"
    );
    let by_period = filtered(&|it| it.from = LocalDate(today)).await;
    assert_eq!(by_period.count, 3);

    let second = filtered(&|it| {
        it.limit = 2;
        it.offset = 1;
    })
    .await;
    assert_eq!(second.count, 4);
    assert_eq!(
        second
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        [rub(-2_000), rub(5_000)]
    );
    let clamped = filtered(&|it| {
        it.limit = 0;
        it.offset = -5;
    })
    .await;
    assert_eq!(
        clamped
            .entries
            .iter()
            .map(|it| it.amount)
            .collect::<Vec<_>>(),
        [rub(3_000)]
    );
    let beyond = filtered(&|it| it.offset = 10).await;
    assert!(beyond.entries.is_empty());
    assert_eq!(beyond.count, 4);
}

/// Кассир видит отмену только своей записанной сегодня оплаты, в том числе с прошлой датой операции («кассир
/// отменяет свою записанную сегодня оплату даже с прошлой датой операции»); оплату продажи с возвратом не отменить и
/// менеджеру.
#[tokio::test]
async fn journal_can_reverse_by_role() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let permissions = [
        UserPermission::CanAcceptPayments,
        UserPermission::CanViewFinance,
    ];
    let cashier = other_employee(&p, "Кассир", &permissions).await;
    state
        .advance_top_up(
            &mut call(),
            cashier.clone(),
            top_up(p.client, p.cash, rub(1_000)),
        )
        .await
        .unwrap();
    state
        .advance_top_up(
            &mut call(),
            ctx.clone(),
            top_up(p.client, p.bank, rub(2_000)),
        )
        .await
        .unwrap();
    state
        .income(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.other_income, rub(3_000), today),
        )
        .await
        .unwrap();
    let flags = |journal: &CashJournalResponse| {
        journal
            .entries
            .iter()
            .map(|it| (it.amount, it.can_reverse))
            .collect::<Vec<_>>()
    };
    let request = journal_request(today, today);
    let seen = state
        .journal(&mut call(), cashier.clone(), request.clone())
        .await
        .unwrap();
    assert_eq!(
        flags(&seen),
        [(rub(3_000), false), (rub(2_000), false), (rub(1_000), true)]
    );
    let yesterday = date(2026, 10, 15);
    let mut backdated = top_up(p.client, p.cash, rub(500));
    backdated.occurred_on = LocalDate(yesterday);
    state
        .advance_top_up(&mut call(), cashier.clone(), backdated)
        .await
        .unwrap();
    let seen = state
        .journal(
            &mut call(),
            cashier.clone(),
            journal_request(yesterday, yesterday),
        )
        .await
        .unwrap();
    assert_eq!(flags(&seen), [(rub(500), true)]);
    let tomorrow = state_at(&p, date(2026, 10, 17));
    let seen = tomorrow
        .journal(&mut call(), cashier, request.clone())
        .await
        .unwrap();
    assert!(seen.entries.iter().all(|it| !it.can_reverse));
    let seen = state
        .journal(&mut call(), ctx.clone(), request.clone())
        .await
        .unwrap();
    assert!(seen.entries.iter().all(|it| it.can_reverse));

    let sale = p.sale(rub(10_000)).await.unwrap();
    p.pay(
        Some(sale),
        domain::testing::cash_payment(p.cash, rub(10_000)),
    )
    .await
    .unwrap()
    .unwrap();
    let ledger = FinanceFixture::ledger().unwrap();
    p.attempt(async |tx| {
        domain::sales::return_sale(ctx, tx, &ledger, sale, rub(5_000), "Return", None).await
    })
    .await
    .unwrap()
    .unwrap();
    let seen = state
        .journal(&mut call(), ctx.clone(), request)
        .await
        .unwrap();
    let payment = seen
        .entries
        .iter()
        .find(|it| it.sale_id == Some(sale))
        .unwrap();
    assert!(!payment.can_reverse);
}

/// Касса недоступного филиала скрыта из журнала и ДДС («касса чужого филиала скрыта во всех проекциях …»).
#[tokio::test]
async fn journal_and_cash_flow_hide_cash_of_inaccessible_branch() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let branch = BranchId::generate();
    sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
        .bind(branch)
        .bind(ctx.org_id)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    let north = p.cash_account(ctx.org_id, Some(branch)).await.unwrap();
    let own = p
        .cash_account(ctx.org_id, Some(p.f.branch_id))
        .await
        .unwrap();
    state
        .advance_top_up(
            &mut call(),
            ctx.clone(),
            top_up(p.client, north, rub(10_000)),
        )
        .await
        .unwrap();
    state
        .transfer(
            &mut call(),
            ctx.clone(),
            transfer_request(north, own, rub(4_000), today),
        )
        .await
        .unwrap();
    sqlx::query("UPDATE employees SET is_owner = false, all_branches_access = false WHERE id = $1")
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
    let mut restricted = with_only(
        ctx,
        &[
            UserPermission::CanViewFinance,
            UserPermission::CanManageFinance,
        ],
    );
    restricted.employee.available_branches =
        athletica_core::auth::BranchAccess::Selected(vec![p.f.branch_id]);

    let journal = state
        .journal(
            &mut call(),
            restricted.clone(),
            journal_request(today, today),
        )
        .await
        .unwrap();
    assert_eq!(journal.count, 1);
    let transfer = &journal.entries[0];
    assert_eq!(transfer.cash_account_id, own);
    assert_eq!(transfer.counter_cash_account_id, None);
    assert!(!transfer.can_reverse);
    let report = state
        .cash_flow(
            &mut call(),
            restricted.clone(),
            cash_flow_request(today, today, Vec::new()),
        )
        .await
        .unwrap();
    assert_eq!(report.closing, rub(4_000));
    let north_only = cash_flow_request(today, today, vec![north]);
    assert_eq!(
        state
            .cash_flow(&mut call(), restricted.clone(), north_only)
            .await
            .unwrap()
            .closing,
        rub(0)
    );
    let mut north_journal = journal_request(today, today);
    north_journal.cash_account_ids = vec![north];
    assert_eq!(
        state
            .journal(&mut call(), restricted, north_journal)
            .await
            .unwrap()
            .count,
        0
    );
}

/// Журнал и ДДС видят только свою организацию, в том числе при отборе по чужим кассам, статьям и клиенту.
#[tokio::test]
async fn journal_and_cash_flow_are_scoped_to_org() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let today = FinanceFixture::today();
    let (other, _) = p.f.other_org().await.unwrap();
    let other_cash = p.cash_account(other.org_id, None).await.unwrap();
    let other_article = p.article(other.org_id, "Чужая", "income").await.unwrap();
    let other_client = p.f.client_of(&other).await.unwrap();
    sqlx::query(
        "INSERT INTO cash_articles (org_id, name, direction, system_code) VALUES ($1, 'Поступления', 'income', 'client_receipts')",
    )
    .bind(other.org_id)
    .execute(&p.f.db.pool)
    .await
    .unwrap();
    state
        .income(
            &mut call(),
            other.clone(),
            operation(other_cash, other_article, rub(7_000), today),
        )
        .await
        .unwrap();
    state
        .advance_top_up(
            &mut call(),
            other.clone(),
            top_up(other_client, other_cash, rub(8_000)),
        )
        .await
        .unwrap();
    state
        .income(
            &mut call(),
            ctx.clone(),
            operation(p.cash, p.other_income, rub(1_000), today),
        )
        .await
        .unwrap();

    let request = journal_request(today, today);
    let own = state
        .journal(&mut call(), ctx.clone(), request.clone())
        .await
        .unwrap();
    assert_eq!(own.count, 1);
    assert_eq!(own.receipts, rub(1_000));
    for change in [
        &(|it: &mut CashJournalRequest| it.cash_account_ids = vec![other_cash])
            as &dyn Fn(&mut CashJournalRequest),
        &|it| it.article_ids = vec![other_article],
        &|it| it.client_id = Some(other_client),
        &|it| it.employee_id = Some(other.employee.id),
    ] {
        let mut filtered = request.clone();
        change(&mut filtered);
        assert_eq!(
            state
                .journal(&mut call(), ctx.clone(), filtered)
                .await
                .unwrap()
                .count,
            0
        );
    }
    let report = state
        .cash_flow(
            &mut call(),
            ctx.clone(),
            cash_flow_request(today, today, Vec::new()),
        )
        .await
        .unwrap();
    assert_eq!(report.closing, rub(1_000));
    assert_eq!(report.rows.len(), 1);
    let foreign = cash_flow_request(today, today, vec![other_cash]);
    assert_eq!(
        state
            .cash_flow(&mut call(), ctx.clone(), foreign)
            .await
            .unwrap()
            .closing,
        rub(0)
    );
    let theirs = state
        .journal(&mut call(), other.clone(), request)
        .await
        .unwrap();
    assert_eq!(theirs.count, 2);
    assert_eq!(theirs.receipts, rub(15_000));
}

/// Перевёрнутый период — `FINANCE_PERIOD_INVALID` раньше проверки прав; без `CAN_VIEW_FINANCE` журнал, ДДС и их
/// выгрузки — `PERMISSION_DENIED` («маршруты финансов отклоняют сотрудника без прав», M20).
#[tokio::test]
async fn period_and_permissions_of_reports() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let coach = with_only(&p.f.ctx, &[]);
    let today = FinanceFixture::today();
    let inverted = journal_request(today, date(2026, 10, 1));
    let error = state
        .journal(&mut call(), coach.clone(), inverted.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FINANCE_PERIOD_INVALID");
    assert_eq!(
        error.to_string(),
        "FINANCE_PERIOD_INVALID: Начало периода позже его конца"
    );
    let error = state
        .journal_export(&mut call(), coach.clone(), inverted)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FINANCE_PERIOD_INVALID");
    let inverted = cash_flow_request(today, date(2026, 10, 1), Vec::new());
    let error = state
        .cash_flow(&mut call(), coach.clone(), inverted.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FINANCE_PERIOD_INVALID");
    let error = state
        .cash_flow_export(&mut call(), coach.clone(), inverted)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "FINANCE_PERIOD_INVALID");

    let request = journal_request(today, today);
    let error = state
        .journal(&mut call(), coach.clone(), request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    let error = state
        .journal_export(&mut call(), coach.clone(), request)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    let request = cash_flow_request(today, today, Vec::new());
    let error = state
        .cash_flow(&mut call(), coach.clone(), request.clone())
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    let error = state
        .cash_flow_export(&mut call(), coach.clone(), request)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    let expense = operation(p.cash, p.rent, rub(100), today);
    let error = state
        .expense(&mut call(), coach.clone(), expense)
        .await
        .unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
}

/// Снимок выгрузки сценария M20/M21 (`e2e/scenarios/money/__snapshots__/exports.spec.ts/…`).
macro_rules! export_snapshot {
    ($name:literal) => {
        include_str!(concat!(
            "../../../../../e2e/scenarios/money/__snapshots__/exports.spec.ts/",
            "M20-M21-выгрузки-журнала-и-ДДС-совпадают-с-экранами/",
            $name
        ))
    };
}

/// Строки снимка [snapshot] с подстановкой идентификатора продажи [sale] вместо `<id:1>`.
fn snapshot_rows(snapshot: &str, sale: SaleId) -> Vec<Vec<String>> {
    let rows: Vec<Vec<String>> = serde_json::from_str(snapshot).unwrap();
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|it| it.replace("<id:1>", &sale.to_string()))
                .collect()
        })
        .collect()
}

/// Строки CSV [bytes]: заголовок и записи, пустое поле — пустая строка.
fn csv_rows(bytes: &[u8]) -> Vec<Vec<String>> {
    let table = read::client_import::parse_csv(bytes).unwrap();
    std::iter::once(table.headers)
        .chain(
            table
                .rows
                .into_iter()
                .map(|row| row.into_iter().map(Option::unwrap_or_default).collect()),
        )
        .collect()
}

/// Строки листа `Data` книги [bytes] в виде CSV-значений: сумма — с двумя знаками, дата — ISO.
fn xlsx_rows(bytes: Vec<u8>) -> Vec<Vec<String>> {
    use calamine::{Data, Reader, Xlsx};
    let mut book = Xlsx::new(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(book.sheet_names(), ["Data"]);
    let range = book.worksheet_range("Data").unwrap();
    range
        .rows()
        .map(|row| {
            row.iter()
                .map(|cell| match cell {
                    Data::String(value) => value.clone(),
                    Data::Float(value) => format!("{value:.2}"),
                    Data::DateTime(value) => {
                        let days = value.as_f64() as i64;
                        date(1899, 12, 30)
                            .checked_add(jiff::Span::new().days(days))
                            .unwrap()
                            .to_string()
                    }
                    Data::Empty => String::new(),
                    other => panic!("неожиданная ячейка {other:?}"),
                })
                .collect()
        })
        .collect()
}

/// Данные сценария M20: продажа клиенту «Вера» на 1000 с оплатой в кассу «Касса» 15.01.2026 и расход 200 по статье
/// «Хозтовары» 03.02.2026 с комментарием-формулой.
async fn m20(p: &FinanceFixture, state: &AppState) -> SaleId {
    let ctx = &p.f.ctx;
    sqlx::query("UPDATE employees SET name = 'Владелец' WHERE id = $1")
        .bind(ctx.employee.id)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE clients SET name = 'Вера' WHERE id = $1")
        .bind(p.client)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE cash_accounts SET name = 'Касса' WHERE id = $1")
        .bind(p.cash)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
    let sale = sale_request(
        p.client,
        rub(100_000),
        date(2026, 1, 15),
        Some(cash_input(p.cash, rub(100_000))),
    );
    let id = sale.id;
    state.create(&mut call(), ctx.clone(), sale).await.unwrap();
    let article = p.article(ctx.org_id, "Хозтовары", "expense").await.unwrap();
    let mut expense = operation(p.cash, article, rub(20_000), date(2026, 2, 3));
    expense.comment = Some("=SUM(A1), \"кавычки\"".into());
    state
        .expense(&mut call(), ctx.clone(), expense)
        .await
        .unwrap();
    id
}

/// Вызов выгрузки с параметром запроса [query].
fn export_call(query: &str) -> Call {
    Call::new(
        Request::builder()
            .uri(format!("/export{query}"))
            .body(Body::empty())
            .unwrap(),
    )
    .0
}

fn header_of(call: &Call, name: header::HeaderName) -> &str {
    call.response_headers.get(name).unwrap().to_str().unwrap()
}

/// Выгрузки журнала и ДДС в CSV и XLSX совпадают со снимками e2e M20/M21: заголовки, порядок строк, числа, даты,
/// защита от формул в CSV; книга — один лист `Data`, суммы и даты — числовые ячейки.
#[tokio::test]
async fn exports_match_e2e_snapshots() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    let sale = m20(&p, &state).await;
    let period = journal_request(date(2026, 1, 1), date(2026, 2, 28));
    let journal = snapshot_rows(export_snapshot!("journal-csv.json"), sale);

    let mut csv = export_call("");
    let bytes = state
        .journal_export(&mut csv, ctx.clone(), period.clone())
        .await
        .unwrap();
    assert_eq!(
        header_of(&csv, header::CONTENT_TYPE),
        "text/csv; charset=UTF-8"
    );
    assert_eq!(
        header_of(&csv, header::CONTENT_DISPOSITION),
        "attachment; filename=cash-journal.csv"
    );
    assert_eq!(csv_rows(&bytes), journal);

    let mut book = export_call("?format=XLSX");
    let bytes = state
        .journal_export(&mut book, ctx.clone(), period.clone())
        .await
        .unwrap();
    assert_eq!(
        header_of(&book, header::CONTENT_TYPE),
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    );
    assert_eq!(
        header_of(&book, header::CONTENT_DISPOSITION),
        "attachment; filename=cash-journal.xlsx"
    );
    let unguarded: Vec<Vec<String>> = journal
        .iter()
        .map(|row| {
            row.iter()
                .map(|it| it.strip_prefix('\'').unwrap_or(it).to_owned())
                .collect()
        })
        .collect();
    assert_eq!(xlsx_rows(bytes), unguarded);

    let flow = cash_flow_request(date(2026, 1, 1), date(2026, 2, 28), Vec::new());
    let expected = snapshot_rows(export_snapshot!("cash-flow-csv.json"), sale);
    let mut csv = export_call("?format=csv");
    let bytes = state
        .cash_flow_export(&mut csv, ctx.clone(), flow.clone())
        .await
        .unwrap();
    assert_eq!(
        header_of(&csv, header::CONTENT_DISPOSITION),
        "attachment; filename=cash-flow.csv"
    );
    assert_eq!(csv_rows(&bytes), expected);
    let mut book = export_call("?format=xlsx");
    let bytes = state
        .cash_flow_export(&mut book, ctx.clone(), flow)
        .await
        .unwrap();
    assert_eq!(
        header_of(&book, header::CONTENT_DISPOSITION),
        "attachment; filename=cash-flow.xlsx"
    );
    assert_eq!(xlsx_rows(bytes), expected);
}

/// Выгрузка берёт все строки, а не страницу запроса; текст-формула в CSV — с апострофом («CSV выгружает все строки
/// независимо от размера страницы»).
#[tokio::test]
async fn journal_export_ignores_page_size() {
    let p = FinanceFixture::new().await.unwrap();
    let state = state(&p);
    let ctx = &p.f.ctx;
    for comment in ["=1+1", " -1+1"] {
        let mut request = top_up(p.client, p.cash, rub(100_000));
        request.comment = Some(comment.into());
        state
            .advance_top_up(&mut call(), ctx.clone(), request)
            .await
            .unwrap();
    }
    let today = FinanceFixture::today();
    let mut request = journal_request(today, today);
    request.limit = 1;
    let page = state
        .journal(&mut call(), ctx.clone(), request.clone())
        .await
        .unwrap();
    assert_eq!((page.entries.len(), page.count), (1, 2));
    let bytes = state
        .journal_export(&mut export_call(""), ctx.clone(), request)
        .await
        .unwrap();
    let rows = csv_rows(&bytes);
    assert_eq!(rows.len(), 3);
    let comments: Vec<&str> = rows[1..].iter().map(|it| it[8].as_str()).collect();
    assert_eq!(comments, ["' -1+1", "'=1+1"]);
}
