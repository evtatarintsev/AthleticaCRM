//! Тексты платежей через шлюз и пополнения баланса организации (`domain/payment`, `DbOrgBalance`).

use crate::Text;

/// `PAYMENT_AMOUNT_NOT_POSITIVE` из `ensurePaymentAmountPositive`: Kotlin отвечает по-русски при любом языке.
pub const PAYMENT_AMOUNT_NOT_POSITIVE: Text = Text {
    ru: "Сумма платежа должна быть положительной",
    en: "Сумма платежа должна быть положительной",
};

/// `BALANCE_AMOUNT_NOT_POSITIVE` пополнения (`DbOrgBalance.replenish`): в Kotlin без перевода.
pub const BALANCE_REPLENISH_NOT_POSITIVE: Text = Text {
    ru: "Сумма пополнения должна быть положительной",
    en: "Сумма пополнения должна быть положительной",
};

/// `BALANCE_AMOUNT_NOT_POSITIVE` списания за вход в кабинет (`DbOrgBalance.charge`): в Kotlin без перевода.
pub const BALANCE_CHARGE_NOT_POSITIVE: Text = Text {
    ru: "Сумма списания должна быть положительной",
    en: "Сумма списания должна быть положительной",
};

/// `BalanceCurrencyMismatch` — валюта суммы не совпадает с валютой организации.
pub const BALANCE_CURRENCY_MISMATCH: Text = Text {
    ru: "Валюта суммы не совпадает с валютой организации",
    en: "Amount currency does not match organization currency",
};

/// `BalanceAmountZero` — нулевая корректировка баланса администратором.
pub const BALANCE_AMOUNT_ZERO: Text = Text {
    ru: "Сумма корректировки не может быть нулевой",
    en: "Adjustment amount cannot be zero",
};

/// `BalanceNoteRequired` — пустое описание операции по балансу.
pub const BALANCE_NOTE_REQUIRED: Text = Text {
    ru: "Комментарий к корректировке обязателен",
    en: "Adjustment note is required",
};
