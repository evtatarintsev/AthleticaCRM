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

/// `TARIFF_NOT_FOUND` — тарифа нет в организации.
pub const TARIFF_NOT_FOUND: Text = Text {
    ru: "Тарифный план не найден",
    en: "Tariff plan not found",
};

/// `TARIFF_PRICE_INVALID` — цена тарифа отрицательная или не в валюте организации.
pub const TARIFF_PRICE_INVALID: Text = Text {
    ru: "Цена тарифа должна быть неотрицательной и в валюте организации",
    en: "The tariff price must be non-negative and in the organization's currency",
};

/// `PaymentHasReturn` — оплату продажи с возвратом отдельно не отменить (`ClientPayments.reverse`).
pub const PAYMENT_HAS_RETURN: Text = Text {
    ru: "По продаже уже оформлен возврат. Отменить её оплату нельзя.",
    en: "This sale already has a return. Its payment cannot be reversed.",
};

/// `SaleNotFound` карточки продажи (`DbSaleDetailView`).
pub const SALE_NOT_FOUND: Text = Text {
    ru: "Продажа не найдена",
    en: "Sale not found",
};

/// `FinancePeriodInvalid` — начало периода журнала или ДДС позже конца (`FinanceRoutes.ensurePeriod`).
pub const FINANCE_PERIOD_INVALID: Text = Text {
    ru: "Начало периода позже его конца",
    en: "The period start is after its end",
};

/// `CashAccountNameTaken` — название кассы занято другой неархивной кассой (`CashAccounts`).
pub const CASH_ACCOUNT_NAME_TAKEN: Text = Text {
    ru: "Название кассы уже занято",
    en: "Cash account name is already taken",
};

/// `CashArticleNameTaken` — название статьи занято в той же группе (`CashArticles`).
pub const CASH_ARTICLE_NAME_TAKEN: Text = Text {
    ru: "Название статьи уже занято",
    en: "Cash article name is already taken",
};

/// `OrgBalanceAccessDenied` — нет права `CAN_MANAGE_ORG_BALANCE` (`requireOrgBalanceAccess`).
pub const ORG_BALANCE_ACCESS_DENIED: Text = Text {
    ru: "Недостаточно прав для баланса организации",
    en: "You do not have permission to manage the organization balance",
};
