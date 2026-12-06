//! Счета, проводки и проверенная двойная запись — аналог `LedgerEntry.kt`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::LedgerKind;
use athletica_core::errors::AppError;
use athletica_core::ids::{CashAccountId, CashArticleId, ClientId, LedgerAccountId, SaleId};
use athletica_core::money::Money;
use i18n::finance::LEDGER_VALIDATION;

/// Наибольшая по модулю сумма проводки в минорных единицах — 18 цифр `ledger_postings.amount`.
const MAX_POSTING_MINOR_UNITS: u64 = 999_999_999_999_999_999;

/// Владелец задаёт вид счёта и исключает невалидные сочетания аналитик (`LedgerOwner`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedgerOwner {
    /// Касса.
    Cash(CashAccountId),
    /// Аванс клиента; остаток кредитовый, то есть отрицательный.
    Advance(ClientId),
    /// Долг клиента по продаже.
    Receivable {
        /// Продажа.
        sale_id: SaleId,
        /// Клиент продажи.
        client_id: ClientId,
    },
    /// Прочий приход по статье.
    Income(CashArticleId),
    /// Прочий расход по статье.
    Expense(CashArticleId),
    /// Выручка от продаж организации.
    Revenue,
    /// Корректировки лицевых счетов клиентов.
    Adjustment,
    /// Начальные остатки касс.
    Opening,
}

impl LedgerOwner {
    /// Вид счёта в колонке `ledger_accounts.kind`.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Cash(_) => "cash",
            Self::Advance(_) => "advance",
            Self::Receivable { .. } => "receivable",
            Self::Income(_) => "income",
            Self::Expense(_) => "expense",
            Self::Revenue => "revenue",
            Self::Adjustment => "adjustment",
            Self::Opening => "opening",
        }
    }

    /// Счёт аванса или долга: их блокирует [`super::Ledger::lock`].
    pub(crate) fn is_client_balance(self) -> bool {
        matches!(self, Self::Advance(_) | Self::Receivable { .. })
    }
}

/// Счёт с проверенным при загрузке владельцем (`LedgerAccount`); создаёт только [`super::Ledger::account`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LedgerAccount {
    /// Идентификатор счёта.
    pub(crate) id: LedgerAccountId,
    /// Владелец счёта.
    pub(crate) owner: LedgerOwner,
}

impl LedgerAccount {
    /// Идентификатор счёта.
    pub fn id(&self) -> LedgerAccountId {
        self.id
    }

    /// Владелец счёта.
    pub fn owner(&self) -> LedgerOwner {
        self.owner
    }
}

/// Одна ненулевая сумма по счёту; статья относится к движению по кассе (`LedgerPosting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerPosting {
    /// Счёт.
    pub account: LedgerAccount,
    /// Сумма: дебет — плюс, кредит — минус.
    pub amount: Money,
    /// Статья ДДС кассовой проводки.
    pub article_id: Option<CashArticleId>,
}

impl LedgerPosting {
    /// Проводка на [amount] по счёту [account] без статьи.
    pub fn new(account: LedgerAccount, amount: Money) -> Self {
        Self {
            account,
            amount,
            article_id: None,
        }
    }

    /// Кассовая проводка на [amount] по счёту [account] со статьёй [article_id].
    pub fn with_article(account: LedgerAccount, amount: Money, article_id: CashArticleId) -> Self {
        Self {
            account,
            amount,
            article_id: Some(article_id),
        }
    }
}

/// Проверенная двойная запись (`LedgerEntry`). Нулевые свёрнутые суммы удаляет шаблон операции до создания.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    /// Вид операции.
    kind: LedgerKind,
    /// Проводки.
    postings: Vec<LedgerPosting>,
}

impl LedgerEntry {
    /// Запись вида [kind] из проводок [postings]: не меньше двух, ненулевые, в валюте организации [ctx],
    /// с нулевой суммой; кассовые проводки, кроме перевода и начального остатка, — со статьёй.
    pub fn of(
        ctx: &EmployeeCtx,
        kind: LedgerKind,
        postings: Vec<LedgerPosting>,
    ) -> Result<Self, AppError> {
        athletica_core::ensure!(
            kind != LedgerKind::Reversal && postings.len() >= 2,
            ledger_error(ctx, "LEDGER_POSTINGS_REQUIRED")
        );
        athletica_core::ensure!(
            postings.iter().all(|p| p.amount.currency == ctx.currency),
            ledger_error(ctx, "LEDGER_CURRENCY_MISMATCH")
        );
        athletica_core::ensure!(
            postings.iter().all(|p| !p.amount.is_zero()),
            ledger_error(ctx, "LEDGER_ZERO_POSTING")
        );
        athletica_core::ensure!(
            postings
                .iter()
                .map(|p| i128::from(p.amount.minor_units))
                .sum::<i128>()
                == 0,
            ledger_error(ctx, "LEDGER_UNBALANCED")
        );
        athletica_core::ensure!(
            postings
                .iter()
                .all(|p| p.amount.minor_units.unsigned_abs() <= MAX_POSTING_MINOR_UNITS),
            ledger_error(ctx, "FINANCE_AMOUNT_TOO_LARGE")
        );
        athletica_core::ensure!(
            postings
                .iter()
                .all(|p| !matches!(p.account.owner, LedgerOwner::Cash(_))
                    || matches!(kind, LedgerKind::Transfer | LedgerKind::Opening)
                    || p.article_id.is_some()),
            ledger_error(ctx, "LEDGER_CASH_ARTICLE_REQUIRED")
        );
        Ok(Self { kind, postings })
    }

    /// Вид операции.
    pub fn kind(&self) -> LedgerKind {
        self.kind
    }

    /// Проводки записи.
    pub fn postings(&self) -> &[LedgerPosting] {
        &self.postings
    }
}

/// Значение `ledger_transactions.kind` вида [kind] — имя `LedgerKind` в нижнем регистре.
pub(crate) fn kind_code(kind: LedgerKind) -> &'static str {
    match kind {
        LedgerKind::Sale => "sale",
        LedgerKind::SaleReturn => "sale_return",
        LedgerKind::Payment => "payment",
        LedgerKind::Payout => "payout",
        LedgerKind::Adjustment => "adjustment",
        LedgerKind::Income => "income",
        LedgerKind::Expense => "expense",
        LedgerKind::Transfer => "transfer",
        LedgerKind::Opening => "opening",
        LedgerKind::Reversal => "reversal",
    }
}

/// Вид операции по значению `ledger_transactions.kind` [code]; неизвестное — ошибка сервера, как
/// `LedgerKind.valueOf`.
pub(crate) fn kind_from_code(code: &str) -> Result<LedgerKind, AppError> {
    [
        LedgerKind::Sale,
        LedgerKind::SaleReturn,
        LedgerKind::Payment,
        LedgerKind::Payout,
        LedgerKind::Adjustment,
        LedgerKind::Income,
        LedgerKind::Expense,
        LedgerKind::Transfer,
        LedgerKind::Opening,
        LedgerKind::Reversal,
    ]
    .into_iter()
    .find(|kind| kind_code(*kind) == code)
    .ok_or_else(|| AppError::Internal(anyhow::anyhow!("Неизвестный вид операции книги {code}")))
}

/// Ошибка общей валидации главной книги с кодом [code] нарушенного правила (`ledgerError`).
pub fn ledger_error(ctx: &EmployeeCtx, code: &str) -> AppError {
    AppError::domain(code, LEDGER_VALIDATION.get(ctx.lang))
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::ids::OrgId;
    use athletica_core::money::Currency;
    use athletica_core::testing::employee_ctx;

    fn account(owner: LedgerOwner) -> LedgerAccount {
        LedgerAccount {
            id: LedgerAccountId::generate(),
            owner,
        }
    }

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    #[test]
    fn balanced_entry_is_accepted() {
        let ctx = employee_ctx(OrgId::generate());
        let revenue = account(LedgerOwner::Revenue);
        let postings = vec![
            LedgerPosting::new(revenue, rub(450_000)),
            LedgerPosting::new(revenue, rub(-450_000)),
        ];
        assert!(LedgerEntry::of(&ctx, LedgerKind::Sale, postings).is_ok());
    }

    #[test]
    fn each_violation_is_rejected_separately() {
        let ctx = employee_ctx(OrgId::generate());
        let revenue = account(LedgerOwner::Revenue);
        let cash = account(LedgerOwner::Cash(CashAccountId::generate()));
        let posting = |minor| LedgerPosting::new(revenue, rub(minor));
        let cases = [
            (vec![posting(1)], "LEDGER_POSTINGS_REQUIRED"),
            (vec![posting(0), posting(0)], "LEDGER_ZERO_POSTING"),
            (vec![posting(10), posting(-9)], "LEDGER_UNBALANCED"),
            (
                vec![
                    posting(10),
                    LedgerPosting::new(revenue, Money::new(-10, Currency::Usd)),
                ],
                "LEDGER_CURRENCY_MISMATCH",
            ),
            (
                vec![LedgerPosting::new(cash, rub(10)), posting(-10)],
                "LEDGER_CASH_ARTICLE_REQUIRED",
            ),
            (
                vec![posting(i64::MIN), posting(i64::MIN)],
                "LEDGER_UNBALANCED",
            ),
            (
                vec![
                    posting(1_000_000_000_000_000_000),
                    posting(-1_000_000_000_000_000_000),
                ],
                "FINANCE_AMOUNT_TOO_LARGE",
            ),
        ];
        for (postings, code) in cases {
            let error = LedgerEntry::of(&ctx, LedgerKind::Sale, postings).unwrap_err();
            assert_eq!(error.code(), code);
        }
        let reversal = LedgerEntry::of(&ctx, LedgerKind::Reversal, vec![posting(10), posting(-10)])
            .unwrap_err();
        assert_eq!(reversal.code(), "LEDGER_POSTINGS_REQUIRED");
        assert_eq!(
            reversal.to_string(),
            "LEDGER_POSTINGS_REQUIRED: Операция нарушает правила главной книги"
        );
    }

    #[test]
    fn cash_requires_article_except_transfer_and_opening() {
        let ctx = employee_ctx(OrgId::generate());
        let cash = account(LedgerOwner::Cash(CashAccountId::generate()));
        let opening = account(LedgerOwner::Opening);
        let postings = vec![
            LedgerPosting::new(cash, rub(10)),
            LedgerPosting::new(opening, rub(-10)),
        ];
        assert!(LedgerEntry::of(&ctx, LedgerKind::Opening, postings.clone()).is_ok());
        assert!(LedgerEntry::of(&ctx, LedgerKind::Transfer, postings).is_ok());
        let with_article = vec![
            LedgerPosting::with_article(cash, rub(10), CashArticleId::generate()),
            LedgerPosting::new(opening, rub(-10)),
        ];
        assert!(LedgerEntry::of(&ctx, LedgerKind::Income, with_article).is_ok());
    }

    #[test]
    fn kind_codes_round_trip() {
        for code in [
            "sale",
            "sale_return",
            "payment",
            "payout",
            "adjustment",
            "income",
            "expense",
            "transfer",
            "opening",
            "reversal",
        ] {
            assert_eq!(kind_code(kind_from_code(code).unwrap()), code);
        }
        assert!(kind_from_code("SALE").is_err());
    }
}
