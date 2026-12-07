//! Прочие приходы, расходы, переводы между кассами и их сторно — аналог `usecases/finance/CashOperations.kt`.
//! Маршруты (`FinanceApi`) переводятся задачей 9.2.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{CashDirection, LedgerKind};
use athletica_core::errors::AppError;
use athletica_core::ids::{CashAccountId, CashArticleId, EmployeeId, LedgerTransactionId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::kotlin_trim;
use jiff::civil::Date;
use sqlx::PgConnection;

use crate::cash_accounts;
use crate::client_payments::require;
use crate::ledger::{Ledger, LedgerOwner, RecordDetails, entries, ledger_error};

/// Приход или расход по статье (`CashOperationRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashOperation {
    /// Касса.
    pub cash_account_id: CashAccountId,
    /// Статья ДДС.
    pub article_id: CashArticleId,
    /// Сумма, положительная.
    pub amount: Money,
    /// Дата операции.
    pub occurred_on: Date,
    /// Контрагент-сотрудник.
    pub counterparty_employee_id: Option<EmployeeId>,
    /// Контрагент текстом.
    pub counterparty_text: Option<String>,
    /// Комментарий.
    pub comment: Option<String>,
}

/// Перевод между кассами (`TransferCashRequest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    /// Касса-источник.
    pub from_cash_account_id: CashAccountId,
    /// Касса-получатель.
    pub to_cash_account_id: CashAccountId,
    /// Сумма, положительная.
    pub amount: Money,
    /// Дата операции.
    pub occurred_on: Date,
    /// Комментарий.
    pub comment: Option<String>,
}

/// Записывает приход или расход [direction] [operation] книгой [ledger] (`CashOperations.record`); статья —
/// неархивная, не группа, не системная и того же направления, иначе `CASH_ARTICLE_NOT_SELECTABLE`. Нужно право
/// `CAN_MANAGE_FINANCE`.
pub async fn record(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    operation: CashOperation,
    direction: CashDirection,
) -> Result<LedgerTransactionId, AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    ensure_amount(ctx, operation.amount)?;
    cash_accounts::ensure_active(ctx, tx, operation.cash_account_id).await?;
    let article = cash_accounts::article_by_id(ctx, tx, operation.article_id).await?;
    athletica_core::ensure!(
        !article.archived
            && !article.is_group
            && article.system_code.is_none()
            && article.direction == direction,
        ledger_error(ctx, "CASH_ARTICLE_NOT_SELECTABLE")
    );
    let income = direction == CashDirection::Income;
    let (kind, offset, amount) = if income {
        (
            LedgerKind::Income,
            LedgerOwner::Income(operation.article_id),
            operation.amount,
        )
    } else {
        (
            LedgerKind::Expense,
            LedgerOwner::Expense(operation.article_id),
            -operation.amount,
        )
    };
    let cash = ledger
        .account(ctx, tx, LedgerOwner::Cash(operation.cash_account_id))
        .await?;
    let offset = ledger.account(ctx, tx, offset).await?;
    let entry = entries::cash(ctx, kind, cash, offset, amount, Some(operation.article_id))?;
    let details = RecordDetails {
        comment: operation.comment,
        counterparty_employee_id: operation.counterparty_employee_id,
        counterparty_text: operation
            .counterparty_text
            .map(|it| kotlin_trim(&it).to_owned())
            .filter(|it| !it.is_empty()),
        ..RecordDetails::default()
    };
    ledger
        .record(ctx, tx, &entry, operation.occurred_on, details)
        .await
}

/// Переводит деньги между двумя разными активными кассами [transfer] книгой [ledger]
/// (`CashOperations.transfer`). Нужно право `CAN_MANAGE_FINANCE`.
pub async fn transfer(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    transfer: Transfer,
) -> Result<LedgerTransactionId, AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    athletica_core::ensure!(
        transfer.from_cash_account_id != transfer.to_cash_account_id,
        ledger_error(ctx, "CASH_TRANSFER_SAME_ACCOUNT")
    );
    ensure_amount(ctx, transfer.amount)?;
    cash_accounts::ensure_active(ctx, tx, transfer.from_cash_account_id).await?;
    cash_accounts::ensure_active(ctx, tx, transfer.to_cash_account_id).await?;
    let to = ledger
        .account(ctx, tx, LedgerOwner::Cash(transfer.to_cash_account_id))
        .await?;
    let from = ledger
        .account(ctx, tx, LedgerOwner::Cash(transfer.from_cash_account_id))
        .await?;
    let entry = entries::cash(ctx, LedgerKind::Transfer, to, from, transfer.amount, None)?;
    let details = RecordDetails {
        comment: transfer.comment,
        ..RecordDetails::default()
    };
    ledger
        .record(ctx, tx, &entry, transfer.occurred_on, details)
        .await
}

/// Сторнирует приход, расход или перевод [id] с причиной [reason] книгой [ledger] (`CashOperations.reverse`).
/// Транзакция другого вида или не найденная — `FINANCE_OPERATION_CANNOT_REVERSE`. Нужно право
/// `CAN_MANAGE_FINANCE`.
pub async fn reverse(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    id: LedgerTransactionId,
    reason: &str,
) -> Result<LedgerTransactionId, AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM ledger_transactions WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *tx)
            .await?;
    athletica_core::ensure!(
        matches!(kind.as_deref(), Some("income" | "expense" | "transfer")),
        ledger_error(ctx, "FINANCE_OPERATION_CANNOT_REVERSE")
    );
    cash_accounts::ensure_transactions_access(ctx, tx, &[id]).await?;
    ledger.reverse(ctx, tx, id, reason).await
}

/// Сумма операции — положительная в валюте организации, иначе `FINANCE_AMOUNT_INVALID`.
fn ensure_amount(ctx: &EmployeeCtx, amount: Money) -> Result<(), AppError> {
    athletica_core::ensure!(
        amount.currency == ctx.currency && amount.is_positive(),
        ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::money::Currency;
    use jiff::civil::date;

    use super::*;
    use crate::testing::{FinanceFixture, MembershipFixture, cash_payment};

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Операция по статье [article] кассы [cash] на [amount] сегодня.
    fn operation(cash: CashAccountId, article: CashArticleId, amount: Money) -> CashOperation {
        CashOperation {
            cash_account_id: cash,
            article_id: article,
            amount,
            occurred_on: FinanceFixture::today(),
            counterparty_employee_id: None,
            counterparty_text: None,
            comment: None,
        }
    }

    fn transfer_of(from: CashAccountId, to: CashAccountId, amount: Money) -> Transfer {
        Transfer {
            from_cash_account_id: from,
            to_cash_account_id: to,
            amount,
            occurred_on: FinanceFixture::today(),
            comment: Some("Инкассация".into()),
        }
    }

    async fn record_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        op: CashOperation,
        direction: CashDirection,
    ) -> Result<LedgerTransactionId, AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| record(ctx, tx, &ledger, op, direction).await)
            .await
            .unwrap()
    }

    async fn transfer_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        transfer_request: Transfer,
    ) -> Result<LedgerTransactionId, AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| transfer(ctx, tx, &ledger, transfer_request).await)
            .await
            .unwrap()
    }

    async fn reverse_at(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        id: LedgerTransactionId,
        day: Date,
    ) -> Result<LedgerTransactionId, AppError> {
        let ledger = Ledger::new(MembershipFixture::noon(day).unwrap());
        p.attempt(async |tx| reverse(ctx, tx, &ledger, id, "Duplicate").await)
            .await
            .unwrap()
    }

    /// Остаток кассы [account].
    async fn balance(p: &FinanceFixture, account: CashAccountId) -> Money {
        let total: rust_decimal::Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(p.amount), 0) FROM ledger_postings p
             JOIN ledger_accounts a ON a.id = p.account_id WHERE a.cash_account_id = $1",
        )
        .bind(account)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        Money::from_db(total, Currency::Rub).unwrap()
    }

    /// «расход перевод журнал и ДДС сходятся включая сторно в другом месяце» (`FinanceTest`) в части записи:
    /// сторно расхода получает дату дня отмены, исходная операция остаётся в своём месяце.
    #[tokio::test]
    async fn expense_transfer_and_reversal_in_another_month() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        record_as(
            &p,
            ctx,
            operation(p.cash, p.other_income, rub(1_000_000)),
            CashDirection::Income,
        )
        .await
        .unwrap();
        let expense = record_as(
            &p,
            ctx,
            operation(p.cash, p.rent, rub(300_000)),
            CashDirection::Expense,
        )
        .await
        .unwrap();
        let moved = transfer_as(&p, ctx, transfer_of(p.cash, p.bank, rub(200_000)))
            .await
            .unwrap();
        assert_eq!(balance(&p, p.cash).await, rub(500_000));
        assert_eq!(balance(&p, p.bank).await, rub(200_000));
        let (article, amount): (Option<CashArticleId>, rust_decimal::Decimal) = sqlx::query_as(
            "SELECT lp.article_id, lp.amount FROM ledger_postings lp JOIN ledger_accounts a ON a.id = lp.account_id
             WHERE lp.transaction_id = $1 AND a.kind = 'cash'",
        )
        .bind(expense)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(
            (article, amount),
            (Some(p.rent), rust_decimal::Decimal::from(-3000))
        );
        let comment: Option<String> =
            sqlx::query_scalar("SELECT comment FROM ledger_transactions WHERE id = $1")
                .bind(moved)
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        assert_eq!(comment.as_deref(), Some("Инкассация"));

        let november = date(2026, 11, 1);
        reverse_at(&p, ctx, expense, november).await.unwrap();
        reverse_at(&p, ctx, moved, november).await.unwrap();
        assert_eq!(balance(&p, p.cash).await, rub(1_000_000));
        assert_eq!(balance(&p, p.bank).await, rub(0));
        let dates: Vec<jiff_sqlx::Date> = sqlx::query_scalar(
            "SELECT occurred_on FROM ledger_transactions WHERE id = $1 OR reverses_id = $1 ORDER BY occurred_on",
        )
        .bind(expense)
        .fetch_all(&p.f.db.pool)
        .await
        .unwrap();
        let dates: Vec<Date> = dates.into_iter().map(|it| it.to_jiff()).collect();
        assert_eq!(dates, [FinanceFixture::today(), november]);
        let error = reverse_at(&p, ctx, expense, november).await.unwrap_err();
        assert_eq!(error.code(), "LEDGER_ALREADY_REVERSED");
    }

    /// «приход по статье и неверное направление архив и перевод в ту же кассу», «отказ в правах и системная
    /// статья не допускаются для прочего расхода» (`FinanceTest`) и чужие касса, статья и сотрудник-контрагент.
    #[tokio::test]
    async fn invalid_operations_are_rejected_and_not_recorded() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let org = ctx.org_id;
        let archived = p.article(org, "Архивная", "income").await.unwrap();
        sqlx::query("UPDATE cash_articles SET archived = true WHERE id = $1")
            .bind(archived)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let group: CashArticleId = sqlx::query_scalar(
            "INSERT INTO cash_articles (org_id, name, direction, is_group) VALUES ($1, 'Помещение', 'expense', true) RETURNING id",
        )
        .bind(org)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        let refunds: CashArticleId =
            sqlx::query_scalar("SELECT id FROM cash_articles WHERE system_code = 'client_refunds'")
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign_cash = p.cash_account(other.org_id, None).await.unwrap();
        let foreign_article = p.article(other.org_id, "Аренда", "expense").await.unwrap();
        let mut restricted = ctx.clone();
        restricted.employee.is_owner = false;
        let expense = CashDirection::Expense;
        let income = CashDirection::Income;
        let counterparty = |employee, text: Option<&str>| CashOperation {
            counterparty_employee_id: employee,
            counterparty_text: text.map(str::to_owned),
            ..operation(p.cash, p.rent, rub(100))
        };
        let cases = [
            (
                &restricted,
                operation(p.cash, p.rent, rub(100)),
                expense,
                "PERMISSION_DENIED",
            ),
            (
                ctx,
                operation(p.cash, p.rent, rub(0)),
                expense,
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                ctx,
                operation(p.cash, p.rent, Money::new(100, Currency::Usd)),
                expense,
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                ctx,
                operation(foreign_cash, p.rent, rub(100)),
                expense,
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                ctx,
                operation(p.cash, foreign_article, rub(100)),
                expense,
                "CASH_ARTICLE_NOT_FOUND",
            ),
            (
                ctx,
                operation(p.cash, refunds, rub(100)),
                expense,
                "CASH_ARTICLE_NOT_SELECTABLE",
            ),
            (
                ctx,
                operation(p.cash, group, rub(100)),
                expense,
                "CASH_ARTICLE_NOT_SELECTABLE",
            ),
            (
                ctx,
                operation(p.cash, archived, rub(100)),
                income,
                "CASH_ARTICLE_NOT_SELECTABLE",
            ),
            (
                ctx,
                operation(p.cash, p.other_income, rub(100)),
                expense,
                "CASH_ARTICLE_NOT_SELECTABLE",
            ),
            (
                ctx,
                counterparty(Some(ctx.employee.id), Some("Иван")),
                expense,
                "FINANCE_COUNTERPARTY_INVALID",
            ),
            (
                ctx,
                counterparty(Some(other.employee.id), None),
                expense,
                "FINANCE_COUNTERPARTY_INVALID",
            ),
        ];
        for (ctx, op, direction, code) in cases {
            let error = record_as(&p, ctx, op.clone(), direction).await.unwrap_err();
            assert_eq!(error.code(), code, "{op:?}");
        }
        let transfers = [
            (
                &restricted,
                transfer_of(p.cash, p.bank, rub(100)),
                "PERMISSION_DENIED",
            ),
            (
                ctx,
                transfer_of(p.cash, p.cash, rub(100)),
                "CASH_TRANSFER_SAME_ACCOUNT",
            ),
            (
                ctx,
                transfer_of(p.cash, p.bank, rub(-100)),
                "FINANCE_AMOUNT_INVALID",
            ),
            (
                ctx,
                transfer_of(foreign_cash, p.bank, rub(100)),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
            (
                ctx,
                transfer_of(p.cash, foreign_cash, rub(100)),
                "CASH_ACCOUNT_NOT_FOUND",
            ),
        ];
        for (ctx, transfer_request, code) in transfers {
            let error = transfer_as(&p, ctx, transfer_request).await.unwrap_err();
            assert_eq!(error.code(), code);
        }
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ledger_transactions")
            .fetch_one(&p.f.db.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);

        let id = record_as(&p, ctx, counterparty(None, Some("  ООО Ромашка ")), expense)
            .await
            .unwrap();
        let text: Option<String> =
            sqlx::query_scalar("SELECT counterparty_text FROM ledger_transactions WHERE id = $1")
                .bind(id)
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap();
        assert_eq!(text.as_deref(), Some("ООО Ромашка"));
        let blank = record_as(
            &p,
            ctx,
            counterparty(Some(ctx.employee.id), Some("  ")),
            expense,
        )
        .await
        .unwrap();
        let (employee, text): (Option<athletica_core::ids::EmployeeId>, Option<String>) = sqlx::query_as(
            "SELECT counterparty_employee_id, counterparty_text FROM ledger_transactions WHERE id = $1",
        )
        .bind(blank)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!((employee, text), (Some(ctx.employee.id), None));
    }

    /// Сторно кассовых операций: права, вид операции, организация и касса недоступного филиала.
    #[tokio::test]
    async fn reversal_checks_permission_kind_org_and_branch() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let today = FinanceFixture::today();
        let branch = athletica_core::ids::BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
            .bind(branch)
            .bind(ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let north = p.cash_account(ctx.org_id, Some(branch)).await.unwrap();
        let expense = record_as(
            &p,
            ctx,
            operation(north, p.rent, rub(100)),
            CashDirection::Expense,
        )
        .await
        .unwrap();
        let payment = p
            .pay(None, cash_payment(p.cash, rub(100)))
            .await
            .unwrap()
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        let mut cashier = ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(athletica_core::permissions::UserPermission::CanAcceptPayments);
        let mut restricted = ctx.clone();
        restricted.employee.is_owner = false;
        restricted
            .employee
            .permissions
            .granted
            .insert(athletica_core::permissions::UserPermission::CanManageFinance);
        restricted.employee.available_branches =
            athletica_core::auth::BranchAccess::Selected(vec![p.f.branch_id]);
        let cases = [
            (&cashier, expense, "PERMISSION_DENIED"),
            (ctx, payment, "FINANCE_OPERATION_CANNOT_REVERSE"),
            (
                ctx,
                LedgerTransactionId::generate(),
                "FINANCE_OPERATION_CANNOT_REVERSE",
            ),
            (&other, expense, "FINANCE_OPERATION_CANNOT_REVERSE"),
            (&restricted, expense, "CASH_ACCOUNT_ACCESS_DENIED"),
        ];
        for (ctx, id, code) in cases {
            let error = reverse_at(&p, ctx, id, today).await.unwrap_err();
            assert_eq!(error.code(), code);
        }
        sqlx::query("UPDATE cash_accounts SET archived = true WHERE id = $1")
            .bind(north)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        reverse_at(&p, ctx, expense, today).await.unwrap();
        assert_eq!(balance(&p, north).await, rub(0));
    }
}
