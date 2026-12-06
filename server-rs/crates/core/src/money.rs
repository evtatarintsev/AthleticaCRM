//! Деньги — аналог `core/money` (`Money`, `Currency`, `MoneyFormat.kt`) и денежных функций `storage/Database.kt`.
//!
//! [`Money`] — единственное допустимое представление денежных значений: сумма в минорных единицах
//! (`i64`, копейки/центы) и валюта. Арифметика разных валют — программная ошибка (паника, как
//! `IllegalArgumentException` в Kotlin): конвертации валют в продукте нет.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Neg, Sub};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::errors::AppError;

/// Валюта денежных операций организации; набор фиксирован, валюта организации задаётся на регистрации.
///
/// В JSON — ISO-код; при чтении регистр не важен, неизвестный код — `UNKNOWN_CURRENCY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Currency {
    /// Российский рубль.
    Rub,
    /// Доллар США.
    Usd,
    /// Евро.
    Eur,
    /// Казахстанский тенге.
    Kzt,
    /// Белорусский рубль.
    Byn,
    /// Украинская гривна.
    Uah,
}

impl Currency {
    /// Все поддерживаемые валюты.
    pub const ALL: [Self; 6] = [
        Self::Rub,
        Self::Usd,
        Self::Eur,
        Self::Kzt,
        Self::Byn,
        Self::Uah,
    ];

    /// Код валюты ISO 4217.
    pub fn code(self) -> &'static str {
        match self {
            Self::Rub => "RUB",
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Kzt => "KZT",
            Self::Byn => "BYN",
            Self::Uah => "UAH",
        }
    }

    /// Символ для отображения после суммы.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Rub => "₽",
            Self::Usd => "$",
            Self::Eur => "€",
            Self::Kzt => "₸",
            Self::Byn => "Br",
            Self::Uah => "₴",
        }
    }

    /// Количество дробных разрядов — сколько минорных единиц в одной основной.
    pub fn fraction_digits(self) -> u32 {
        2
    }

    /// Валюта по коду [code] без учёта регистра; неизвестный код — `UNKNOWN_CURRENCY`.
    pub fn from_code(code: &str) -> Result<Self, AppError> {
        Self::ALL
            .into_iter()
            .find(|currency| currency.code().eq_ignore_ascii_case(code))
            .ok_or_else(|| {
                AppError::domain("UNKNOWN_CURRENCY", format!("Неизвестная валюта: {code}"))
            })
    }
}

impl TryFrom<String> for Currency {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_code(&value)
    }
}

impl From<Currency> for String {
    fn from(value: Currency) -> Self {
        value.code().to_owned()
    }
}

/// Денежная сумма в конкретной валюте.
///
/// В JSON — объект `{"minorUnits": 120050, "currency": "RUB"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Money {
    /// Сумма в минорных единицах (`fraction_digits` разрядов на основную единицу); может быть отрицательной.
    pub minor_units: i64,
    /// Валюта суммы.
    pub currency: Currency,
}

impl Money {
    /// Сумма [minor_units] минорных единиц валюты [currency].
    pub fn new(minor_units: i64, currency: Currency) -> Self {
        Self {
            minor_units,
            currency,
        }
    }

    /// Нулевая сумма в валюте [currency].
    pub fn zero(currency: Currency) -> Self {
        Self::new(0, currency)
    }

    /// Сумма всех [items] в валюте [currency]; пустой набор — ноль. Другая валюта — паника.
    pub fn sum(items: impl IntoIterator<Item = Money>, currency: Currency) -> Self {
        items
            .into_iter()
            .fold(Self::zero(currency), |acc, item| acc + item)
    }

    /// Истина, если сумма равна нулю.
    pub fn is_zero(self) -> bool {
        self.minor_units == 0
    }

    /// Истина, если сумма строго больше нуля.
    pub fn is_positive(self) -> bool {
        self.minor_units > 0
    }

    /// Истина, если сумма строго меньше нуля.
    pub fn is_negative(self) -> bool {
        self.minor_units < 0
    }

    /// Сумма из значения денежной колонки `NUMERIC` [value] в валюте [currency]; дробь мельче минорной
    /// единицы отбрасывается, как `movePointRight(...).toLong()` в Kotlin. Значение вне `i64` — ошибка сервера.
    pub fn from_db(value: Decimal, currency: Currency) -> Result<Self, AppError> {
        let mut scaled = value.trunc_with_scale(currency.fraction_digits());
        scaled.rescale(currency.fraction_digits());
        let minor_units = i64::try_from(scaled.mantissa()).map_err(|_| {
            AppError::Internal(anyhow::anyhow!("Сумма {value} не помещается в Money"))
        })?;
        Ok(Self::new(minor_units, currency))
    }

    /// Значение для денежной колонки `NUMERIC` с масштабом валюты.
    pub fn to_db(self) -> Decimal {
        Decimal::new(self.minor_units, self.currency.fraction_digits())
    }

    /// Человекочитаемая сумма: тысячи через неразрывный пробел, дробь через запятую, минус «−» (U+2212),
    /// символ валюты через пробел: `1 200,50 ₽`, `−1 200,50 ₽`, `0,00 ₽`. Модуль `i64::MIN` — `i64::MAX`, как в Kotlin.
    pub fn formatted(self) -> String {
        let scale = 10_i64.pow(self.currency.fraction_digits());
        let abs = self.minor_units.saturating_abs();
        let major = (abs / scale).to_string();
        let mut out = String::new();
        if self.minor_units < 0 {
            out.push('−');
        }
        major.chars().enumerate().for_each(|(i, c)| {
            if i > 0 && (major.len() - i).is_multiple_of(3) {
                out.push('\u{a0}');
            }
            out.push(c);
        });
        if self.currency.fraction_digits() > 0 {
            let digits = self.currency.fraction_digits() as usize;
            out.push_str(&format!(",{:0digits$}", abs % scale));
        }
        out.push(' ');
        out.push_str(self.currency.symbol());
        out
    }

    /// Паника при смешении валют — программная ошибка.
    fn require_same_currency(self, other: Money) {
        assert!(
            self.currency == other.currency,
            "Cannot mix currencies: {:?} vs {:?}",
            self.currency,
            other.currency
        );
    }
}

impl Add for Money {
    type Output = Money;

    fn add(self, other: Money) -> Money {
        self.require_same_currency(other);
        Money::new(self.minor_units + other.minor_units, self.currency)
    }
}

impl Sub for Money {
    type Output = Money;

    fn sub(self, other: Money) -> Money {
        self.require_same_currency(other);
        Money::new(self.minor_units - other.minor_units, self.currency)
    }
}

impl Neg for Money {
    type Output = Money;

    fn neg(self) -> Money {
        Money::new(-self.minor_units, self.currency)
    }
}

impl PartialOrd for Money {
    /// Сравнение по величине; разные валюты — паника, как `compareTo` в Kotlin.
    fn partial_cmp(&self, other: &Money) -> Option<Ordering> {
        self.require_same_currency(*other);
        Some(self.minor_units.cmp(&other.minor_units))
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatted())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    const NBSP: char = '\u{a0}';

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    #[test]
    fn currency_from_accepts_supported_codes_case_insensitive() {
        Currency::ALL
            .iter()
            .for_each(|c| assert_eq!(Currency::from_code(c.code()).unwrap(), *c));
        assert_eq!(Currency::from_code("rub").unwrap(), Currency::Rub);
    }

    #[test]
    fn currency_from_rejects_unknown_and_empty() {
        assert_eq!(
            Currency::from_code("XXX").unwrap_err().code(),
            "UNKNOWN_CURRENCY"
        );
        assert!(Currency::from_code("").is_err());
    }

    #[test]
    fn currency_json_is_iso_code() {
        assert_eq!(serde_json::to_string(&Currency::Usd).unwrap(), r#""USD""#);
        assert_eq!(
            serde_json::from_str::<Currency>(r#""EUR""#).unwrap(),
            Currency::Eur
        );
        assert!(serde_json::from_str::<Currency>(r#""XXX""#).is_err());
    }

    #[test]
    fn arithmetic_within_currency() {
        assert_eq!(rub(10_000) + rub(5_000), rub(15_000));
        assert_eq!(rub(10_000) - rub(5_000), rub(5_000));
        assert_eq!(rub(5_000) - rub(10_000), rub(-5_000));
        assert_eq!(-rub(10_000), rub(-10_000));
        assert_eq!(-(-rub(10_000)), rub(10_000));
    }

    #[test]
    #[should_panic(expected = "Cannot mix currencies")]
    fn plus_of_different_currencies_panics() {
        let _ = rub(10_000) + Money::new(10_000, Currency::Usd);
    }

    #[test]
    #[should_panic(expected = "Cannot mix currencies")]
    fn minus_of_different_currencies_panics() {
        let _ = rub(10_000) - Money::new(10_000, Currency::Usd);
    }

    #[test]
    #[should_panic(expected = "Cannot mix currencies")]
    fn compare_of_different_currencies_panics() {
        let _ = rub(10_000) < Money::new(10_000, Currency::Usd);
    }

    #[test]
    fn compares_by_minor_units() {
        assert!(rub(5_000) < rub(10_000));
        assert!(rub(10_000) > rub(5_000));
        assert_eq!(rub(10_000), Money::new(10_000, Currency::Rub));
    }

    #[test]
    fn sign_predicates() {
        let zero = Money::zero(Currency::Rub);
        assert!(zero.is_zero() && !zero.is_positive() && !zero.is_negative());
        assert!(rub(10_000).is_positive() && !rub(10_000).is_zero());
        assert!((-rub(10_000)).is_negative());
        assert_eq!(Money::zero(Currency::Usd), Money::new(0, Currency::Usd));
    }

    #[test]
    fn sum_of_items_and_of_empty() {
        assert_eq!(
            Money::sum([rub(10_000), rub(5_000), -rub(5_000)], Currency::Rub),
            rub(10_000)
        );
        assert_eq!(Money::sum([], Currency::Rub), Money::zero(Currency::Rub));
    }

    #[test]
    fn json_is_object_with_minor_units_and_currency() {
        let json = serde_json::to_string(&rub(120_050)).unwrap();
        assert_eq!(json, r#"{"minorUnits":120050,"currency":"RUB"}"#);
        assert_eq!(serde_json::from_str::<Money>(&json).unwrap(), rub(120_050));
    }

    #[test]
    fn formatted_like_kotlin() {
        assert_eq!(rub(120_050).formatted(), format!("1{NBSP}200,50 ₽"));
        assert_eq!(rub(-120_050).formatted(), format!("−1{NBSP}200,50 ₽"));
        assert_eq!(rub(0).formatted(), "0,00 ₽");
        assert_eq!(
            rub(123_456_789).formatted(),
            format!("1{NBSP}234{NBSP}567,89 ₽")
        );
        assert_eq!(rub(5).formatted(), "0,05 ₽");
        assert_eq!(rub(50).formatted(), "0,50 ₽");
        assert_eq!(rub(99_999).formatted(), "999,99 ₽");
        assert_eq!(Money::new(50_000, Currency::Usd).formatted(), "500,00 $");
        assert_eq!(Money::new(50_000, Currency::Eur).formatted(), "500,00 €");
        assert_eq!(Money::new(50_000, Currency::Kzt).formatted(), "500,00 ₸");
        assert_eq!(Money::new(50_000, Currency::Byn).formatted(), "500,00 Br");
        assert_eq!(Money::new(50_000, Currency::Uah).formatted(), "500,00 ₴");
    }

    #[test]
    fn formatted_handles_i64_min_like_kotlin() {
        assert_eq!(
            Money::new(i64::MIN, Currency::Rub).formatted(),
            format!("−92{NBSP}233{NBSP}720{NBSP}368{NBSP}547{NBSP}758,07 ₽")
        );
    }

    #[test]
    fn db_round_trip() {
        let value = Decimal::from_str("1200.50").unwrap();
        assert_eq!(Money::from_db(value, Currency::Rub).unwrap(), rub(120_050));
        assert_eq!(rub(120_050).to_db().to_string(), "1200.50");
        assert_eq!(rub(-5).to_db().to_string(), "-0.05");
        assert_eq!(
            Money::from_db(Decimal::from(12), Currency::Rub).unwrap(),
            rub(1_200)
        );
    }

    #[test]
    fn from_db_truncates_below_minor_unit() {
        let value = Decimal::from_str("1.239").unwrap();
        assert_eq!(Money::from_db(value, Currency::Rub).unwrap(), rub(123));
        let negative = Decimal::from_str("-1.239").unwrap();
        assert_eq!(Money::from_db(negative, Currency::Rub).unwrap(), rub(-123));
    }

    #[test]
    fn from_db_rejects_value_out_of_i64() {
        let huge = Decimal::from_str("100000000000000000000").unwrap();
        assert_eq!(
            Money::from_db(huge, Currency::Rub).unwrap_err().code(),
            "INTERNAL_ERROR"
        );
    }
}
