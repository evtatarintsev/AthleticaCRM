//! Шаблоны всех денежных событий (`LedgerEntries`, таблица «Шаблоны проводок» в `docs/ledger.md`).
//! Знак остатка аванса обратен видимой клиенту сумме.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::LedgerKind;
use athletica_core::errors::AppError;
use athletica_core::ids::CashArticleId;
use athletica_core::money::Money;

use super::{LedgerAccount, LedgerEntry, LedgerPosting};

/// Продажа на [amount]: растёт долг [receivable] и выручка [revenue].
pub fn sale(
    ctx: &EmployeeCtx,
    receivable: LedgerAccount,
    revenue: LedgerAccount,
    amount: Money,
) -> Result<LedgerEntry, AppError> {
    LedgerEntry::of(
        ctx,
        LedgerKind::Sale,
        vec![
            LedgerPosting::new(receivable, amount),
            LedgerPosting::new(revenue, -amount),
        ],
    )
}

/// Оплата кассовыми частями [cash] и с аванса [from_advance] при долге [debt]: сначала гасится долг
/// [receivable], переплата зачисляется на аванс [advance].
pub fn payment(
    ctx: &EmployeeCtx,
    cash: Vec<LedgerPosting>,
    advance: LedgerAccount,
    receivable: Option<LedgerAccount>,
    from_advance: Money,
    debt: Money,
) -> Result<LedgerEntry, AppError> {
    let zero = Money::zero(ctx.currency);
    let total = Money::sum(cash.iter().map(|p| p.amount), ctx.currency) + from_advance;
    let paid = min(total, debt);
    let advance_change = from_advance - max(total - debt, zero);
    let mut postings = cash;
    postings.extend(
        receivable
            .filter(|_| !paid.is_zero())
            .map(|it| LedgerPosting::new(it, -paid)),
    );
    if !advance_change.is_zero() {
        postings.push(LedgerPosting::new(advance, advance_change));
    }
    LedgerEntry::of(ctx, LedgerKind::Payment, postings)
}

/// Возврат [amount] при долге [debt]: уменьшает выручку [revenue], сначала гасит долг [receivable], остаток
/// зачисляет на аванс [advance].
pub fn sale_return(
    ctx: &EmployeeCtx,
    revenue: LedgerAccount,
    receivable: LedgerAccount,
    advance: LedgerAccount,
    amount: Money,
    debt: Money,
) -> Result<LedgerEntry, AppError> {
    let debt_reduction = min(amount, debt);
    let credit = amount - debt_reduction;
    let mut postings = vec![LedgerPosting::new(revenue, amount)];
    if !debt_reduction.is_zero() {
        postings.push(LedgerPosting::new(receivable, -debt_reduction));
    }
    if !credit.is_zero() {
        postings.push(LedgerPosting::new(advance, -credit));
    }
    LedgerEntry::of(ctx, LedgerKind::SaleReturn, postings)
}

/// Выплата [amount] клиенту с аванса [advance] из кассы [cash] по статье [article_id].
pub fn payout(
    ctx: &EmployeeCtx,
    advance: LedgerAccount,
    cash: LedgerAccount,
    amount: Money,
    article_id: CashArticleId,
) -> Result<LedgerEntry, AppError> {
    LedgerEntry::of(
        ctx,
        LedgerKind::Payout,
        vec![
            LedgerPosting::new(advance, amount),
            LedgerPosting::with_article(cash, -amount, article_id),
        ],
    )
}

/// Корректировка аванса [advance] на [amount] против счёта корректировок [adjustment]; кассы не затрагивает.
pub fn adjustment(
    ctx: &EmployeeCtx,
    advance: LedgerAccount,
    adjustment: LedgerAccount,
    amount: Money,
) -> Result<LedgerEntry, AppError> {
    LedgerEntry::of(
        ctx,
        LedgerKind::Adjustment,
        vec![
            LedgerPosting::new(advance, -amount),
            LedgerPosting::new(adjustment, amount),
        ],
    )
}

/// Кассовая операция вида [kind]: [amount] по кассе [cash] против счёта [offset] со статьёй [article_id].
pub fn cash(
    ctx: &EmployeeCtx,
    kind: LedgerKind,
    cash: LedgerAccount,
    offset: LedgerAccount,
    amount: Money,
    article_id: Option<CashArticleId>,
) -> Result<LedgerEntry, AppError> {
    LedgerEntry::of(
        ctx,
        kind,
        vec![
            LedgerPosting {
                account: cash,
                amount,
                article_id,
            },
            LedgerPosting::new(offset, -amount),
        ],
    )
}

/// Меньшая из сумм [a] и [b] (`minOf`); разные валюты — паника.
fn min(a: Money, b: Money) -> Money {
    if a <= b { a } else { b }
}

/// Большая из сумм [a] и [b] (`maxOf`); разные валюты — паника.
fn max(a: Money, b: Money) -> Money {
    if a >= b { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LedgerOwner;
    use athletica_core::ids::{CashAccountId, ClientId, LedgerAccountId, OrgId, SaleId};
    use athletica_core::money::Currency;
    use athletica_core::testing::employee_ctx;

    /// Счета одного клиента и продажи — как у Kotlin-тестов `FinanceTest`.
    struct Accounts {
        cash: LedgerAccount,
        bank: LedgerAccount,
        advance: LedgerAccount,
        receivable: LedgerAccount,
        revenue: LedgerAccount,
        adjustment: LedgerAccount,
    }

    fn accounts() -> Accounts {
        let account = |owner| LedgerAccount {
            id: LedgerAccountId::generate(),
            owner,
        };
        let client_id = ClientId::generate();
        Accounts {
            cash: account(LedgerOwner::Cash(CashAccountId::generate())),
            bank: account(LedgerOwner::Cash(CashAccountId::generate())),
            advance: account(LedgerOwner::Advance(client_id)),
            receivable: account(LedgerOwner::Receivable {
                sale_id: SaleId::generate(),
                client_id,
            }),
            revenue: account(LedgerOwner::Revenue),
            adjustment: account(LedgerOwner::Adjustment),
        }
    }

    fn rub(major: i64) -> Money {
        Money::new(major * 100, Currency::Rub)
    }

    fn amounts(entry: &LedgerEntry) -> Vec<(LedgerAccount, Money)> {
        entry
            .postings()
            .iter()
            .map(|p| (p.account, p.amount))
            .collect()
    }

    #[test]
    fn sale_increases_debt_and_revenue() {
        let ctx = employee_ctx(OrgId::generate());
        let a = accounts();
        let entry = sale(&ctx, a.receivable, a.revenue, rub(4500)).unwrap();
        assert_eq!(entry.kind(), LedgerKind::Sale);
        assert_eq!(
            amounts(&entry),
            [(a.receivable, rub(4500)), (a.revenue, rub(-4500))]
        );
        assert_eq!(
            sale(&ctx, a.receivable, a.revenue, rub(0))
                .unwrap_err()
                .code(),
            "LEDGER_ZERO_POSTING"
        );
    }

    #[test]
    fn mixed_cash_payment_credits_overpayment_to_advance() {
        let ctx = employee_ctx(OrgId::generate());
        let a = accounts();
        let article = CashArticleId::generate();
        let cash = vec![
            LedgerPosting::with_article(a.cash, rub(2000), article),
            LedgerPosting::with_article(a.bank, rub(3000), article),
        ];
        let entry = payment(&ctx, cash, a.advance, Some(a.receivable), rub(0), rub(4500)).unwrap();
        assert_eq!(entry.kind(), LedgerKind::Payment);
        assert_eq!(
            amounts(&entry),
            [
                (a.cash, rub(2000)),
                (a.bank, rub(3000)),
                (a.receivable, rub(-4500)),
                (a.advance, rub(-500)),
            ]
        );
    }

    #[test]
    fn payment_from_advance_and_top_up() {
        let ctx = employee_ctx(OrgId::generate());
        let a = accounts();
        let article = CashArticleId::generate();
        let top_up = payment(
            &ctx,
            vec![LedgerPosting::with_article(a.cash, rub(1000), article)],
            a.advance,
            None,
            rub(0),
            rub(0),
        )
        .unwrap();
        assert_eq!(
            amounts(&top_up),
            [(a.cash, rub(1000)), (a.advance, rub(-1000))]
        );
        let from_advance = payment(
            &ctx,
            Vec::new(),
            a.advance,
            Some(a.receivable),
            rub(800),
            rub(800),
        )
        .unwrap();
        assert_eq!(
            amounts(&from_advance),
            [(a.receivable, rub(-800)), (a.advance, rub(800))]
        );
        let overpaid = payment(
            &ctx,
            vec![LedgerPosting::with_article(a.cash, rub(5000), article)],
            a.advance,
            Some(a.receivable),
            rub(1000),
            rub(4500),
        )
        .unwrap();
        assert_eq!(
            amounts(&overpaid),
            [
                (a.cash, rub(5000)),
                (a.receivable, rub(-4500)),
                (a.advance, rub(-500))
            ]
        );
    }

    #[test]
    fn sale_return_reduces_debt_first_then_credits_advance() {
        let ctx = employee_ctx(OrgId::generate());
        let a = accounts();
        let partly_paid = sale_return(
            &ctx,
            a.revenue,
            a.receivable,
            a.advance,
            rub(3000),
            rub(2500),
        )
        .unwrap();
        assert_eq!(partly_paid.kind(), LedgerKind::SaleReturn);
        assert_eq!(
            amounts(&partly_paid),
            [
                (a.revenue, rub(3000)),
                (a.receivable, rub(-2500)),
                (a.advance, rub(-500))
            ]
        );
        let paid =
            sale_return(&ctx, a.revenue, a.receivable, a.advance, rub(1000), rub(0)).unwrap();
        assert_eq!(
            amounts(&paid),
            [(a.revenue, rub(1000)), (a.advance, rub(-1000))]
        );
        let unpaid = sale_return(
            &ctx,
            a.revenue,
            a.receivable,
            a.advance,
            rub(1000),
            rub(4500),
        )
        .unwrap();
        assert_eq!(
            amounts(&unpaid),
            [(a.revenue, rub(1000)), (a.receivable, rub(-1000))]
        );
    }

    #[test]
    fn payout_adjustment_and_cash_operations() {
        let ctx = employee_ctx(OrgId::generate());
        let a = accounts();
        let article = CashArticleId::generate();
        let out = payout(&ctx, a.advance, a.cash, rub(800), article).unwrap();
        assert_eq!(out.kind(), LedgerKind::Payout);
        assert_eq!(amounts(&out), [(a.advance, rub(800)), (a.cash, rub(-800))]);
        assert_eq!(out.postings()[1].article_id, Some(article));

        let adjusted = adjustment(&ctx, a.advance, a.adjustment, rub(-500)).unwrap();
        assert_eq!(adjusted.kind(), LedgerKind::Adjustment);
        assert_eq!(
            amounts(&adjusted),
            [(a.advance, rub(500)), (a.adjustment, rub(-500))]
        );

        let transfer = cash(&ctx, LedgerKind::Transfer, a.bank, a.cash, rub(300), None).unwrap();
        assert_eq!(
            amounts(&transfer),
            [(a.bank, rub(300)), (a.cash, rub(-300))]
        );
        let expense_without_article = cash(
            &ctx,
            LedgerKind::Expense,
            a.cash,
            a.adjustment,
            rub(-300),
            None,
        )
        .unwrap_err();
        assert_eq!(
            expense_without_article.code(),
            "LEDGER_CASH_ARTICLE_REQUIRED"
        );
    }
}
