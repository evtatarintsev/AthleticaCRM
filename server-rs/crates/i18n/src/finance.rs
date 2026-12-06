//! Тексты раздела «Финансы»: главная книга, платежи клиентов, тарифы.

use crate::Text;

/// `FinanceAccessDenied` — отказ в финансовой операции (`requireFinancePermission`).
pub const FINANCE_ACCESS_DENIED: Text = Text {
    ru: "Недостаточно прав для финансовой операции",
    en: "You do not have permission for this financial operation",
};

/// `LedgerValidationMessage` — запись нарушает правила главной книги (`ledgerError`).
pub const LEDGER_VALIDATION: Text = Text {
    ru: "Операция нарушает правила главной книги",
    en: "The operation violates ledger rules",
};

/// `TARIFF_NOT_FOUND` из `DbTariffPlans`: Kotlin отвечает по-русски при любом языке, перевода нет.
pub const TARIFF_NOT_FOUND: Text = Text {
    ru: "Тарифный план не найден",
    en: "Тарифный план не найден",
};
