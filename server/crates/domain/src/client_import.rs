//! Разбор значений ячеек импорта клиентов — аналог `usecases/clients/import/ValueParsers.kt`.
//!
//! Локали не угадываются: неоднозначные значения пользователь сопоставляет на шаге маппинга. Пустая или
//! пробельная ячейка — `Ok(None)`, нераспознанная — `Err` с кодом и исходным значением, как `Parsed.Invalid`.

use athletica_core::enums::Gender;
use athletica_core::money::{Currency, Money};
use athletica_core::values::{NonBlankName, kotlin_trim};
use jiff::civil::Date;

/// Результат разбора ячейки: значение или причина ошибки (`Parsed` в Kotlin).
pub type Parsed<T> = Result<T, String>;

/// Форматы дат по умолчанию, если пользователь не задал свой; побеждает первый подошедший.
pub const DEFAULT_DATE_FORMATS: [&str; 5] = [
    "dd.MM.yyyy",
    "yyyy-MM-dd",
    "dd/MM/yyyy",
    "dd-MM-yyyy",
    "d.M.yyyy",
];

/// Пол по пользовательскому маппингу [mapping] (значение ячейки → пол): пусто — `None` (уровнем выше — пол по
/// умолчанию), значение вне маппинга — `UNMAPPED_GENDER_VALUE`.
pub fn parse_gender(
    raw: Option<&str>,
    mapping: impl Fn(&str) -> Option<Gender>,
) -> Parsed<Option<Gender>> {
    let trimmed = kotlin_trim(raw.unwrap_or_default());
    if trimmed.is_empty() {
        return Ok(None);
    }
    mapping(trimmed)
        .map(Some)
        .ok_or_else(|| format!("UNMAPPED_GENDER_VALUE: {trimmed}"))
}

/// Дата по шаблону [custom_pattern] (строго) или, если он не задан, по [`DEFAULT_DATE_FORMATS`]; пусто — `None`.
pub fn parse_date(raw: Option<&str>, custom_pattern: Option<&str>) -> Parsed<Option<Date>> {
    let trimmed = kotlin_trim(raw.unwrap_or_default());
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = match custom_pattern {
        Some(pattern) => date_by_pattern(trimmed, pattern),
        None => DEFAULT_DATE_FORMATS
            .iter()
            .find_map(|pattern| date_by_pattern(trimmed, pattern)),
    };
    parsed
        .map(Some)
        .ok_or_else(|| format!("INVALID_DATE: {trimmed}"))
}

/// Число с запятой или точкой и пробелами (в том числе неразрывными) между разрядами; пусто — `None`.
/// Не конечное значение (`NaN`, бесконечность) — ошибка.
pub fn parse_decimal(raw: Option<&str>) -> Parsed<Option<f64>> {
    let trimmed = kotlin_trim(raw.unwrap_or_default());
    if trimmed.is_empty() {
        return Ok(None);
    }
    let normalized = trimmed.replace([' ', '\u{A0}'], "").replace(',', ".");
    normalized
        .parse::<f64>()
        .ok()
        .filter(|it| it.is_finite())
        .map(Some)
        .ok_or_else(|| format!("INVALID_DECIMAL: {trimmed}"))
}

/// Денежная сумма в валюте [currency] без промежуточного `f64`: знак, запятая или точка, пробелы между разрядами.
/// Дробных знаков больше, чем у валюты, — `TOO_MANY_FRACTION_DIGITS`; пусто — `None`.
pub fn parse_money(raw: Option<&str>, currency: Currency) -> Parsed<Option<Money>> {
    let trimmed = kotlin_trim(raw.unwrap_or_default());
    if trimmed.is_empty() {
        return Ok(None);
    }
    let invalid = || format!("INVALID_DECIMAL: {trimmed}");
    let normalized = trimmed.replace([' ', '\u{A0}'], "").replace(',', ".");
    let (negative, unsigned) = match normalized.strip_prefix(['+', '-']) {
        Some(rest) => (normalized.starts_with('-'), rest),
        None => (false, normalized.as_str()),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|it| it.is_ascii_digit());
    if !digits(whole) || !digits(fraction) || (whole.is_empty() && fraction.is_empty()) {
        return Err(invalid());
    }
    let fraction_digits = currency.fraction_digits() as usize;
    if fraction.len() > fraction_digits {
        return Err(format!("TOO_MANY_FRACTION_DIGITS: {trimmed}"));
    }
    let minor = format!("{whole}{fraction:0<fraction_digits$}");
    let minor: i64 = if minor.is_empty() {
        0
    } else {
        minor.parse().map_err(|_| invalid())?
    };
    Ok(Some(Money::new(
        if negative { -minor } else { minor },
        currency,
    )))
}

/// Имя клиента без пробелов по краям; пустое — `EMPTY_NAME`. Хвосты вида «(чт,сб)» остаются в имени.
pub fn parse_name(raw: Option<&str>) -> Parsed<NonBlankName> {
    NonBlankName::try_from(raw.unwrap_or_default().to_owned()).map_err(|_| "EMPTY_NAME".to_owned())
}

/// Элемент шаблона даты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    /// День месяца.
    Day,
    /// Месяц.
    Month,
    /// Год.
    Year,
}

/// Числовое поле шаблона: [field] из [min]–[max] цифр (`NumberPrinterParser`).
#[derive(Debug, Clone, Copy)]
struct Number {
    /// Поле даты.
    field: Field,
    /// Наименьшее число цифр.
    min: usize,
    /// Наибольшее число цифр.
    max: usize,
    /// Двузначный год `yy`: 2000 + значение.
    reduced: bool,
    /// Год `yyyy` (`SignStyle.EXCEEDS_PAD`): в строгом режиме без знака — ровно [min] цифр, но, в отличие от
    /// поля фиксированной ширины, цифры за следующими полями не резервирует.
    exact: bool,
}

impl Number {
    /// Поле фиксированной ширины: его цифры резервируются за предыдущим полем переменной ширины.
    fn is_fixed(self) -> bool {
        self.min == self.max
    }
}

/// Элемент разобранного шаблона.
#[derive(Debug, Clone)]
enum Token {
    /// Числовое поле.
    Number(Number),
    /// Литерал.
    Literal(char),
}

/// Дата из [value] по шаблону `DateTimeFormatter` [pattern] в строгом режиме (`ResolverStyle.STRICT`, год `y`
/// как `u`): несуществующий день — `None`. Поддержаны числовые поля `d`, `dd`, `M`, `MM`, `y…`/`u…` и
/// литералы (в том числе в кавычках); шаблон с иными буквами (названия месяцев, эра) даёт `None`.
fn date_by_pattern(value: &str, pattern: &str) -> Option<Date> {
    let tokens = date_pattern(&pattern.replace('y', "u"))?;
    let chars: Vec<char> = value.chars().collect();
    let mut pos = 0;
    let (mut day, mut month, mut year) = (None, None, None);
    for (index, token) in tokens.iter().enumerate() {
        match token {
            Token::Literal(c) => {
                if chars.get(pos) != Some(c) {
                    return None;
                }
                pos += 1;
            }
            Token::Number(number) => {
                let reserved: usize = if number.is_fixed() {
                    0
                } else {
                    tokens[index + 1..]
                        .iter()
                        .map_while(|it| match it {
                            Token::Number(next) if next.is_fixed() => Some(next.max),
                            _ => None,
                        })
                        .sum()
                };
                let available = chars[pos..]
                    .iter()
                    .take(number.max + reserved)
                    .take_while(|it| it.is_ascii_digit())
                    .count();
                let width = available
                    .saturating_sub(reserved)
                    .max(number.min)
                    .min(number.max);
                if width > available || (number.exact && width > number.min) {
                    return None;
                }
                let parsed: i64 = chars[pos..pos + width]
                    .iter()
                    .collect::<String>()
                    .parse()
                    .ok()?;
                pos += width;
                let parsed = if number.reduced {
                    2000 + parsed
                } else {
                    parsed
                };
                let slot = match number.field {
                    Field::Day => &mut day,
                    Field::Month => &mut month,
                    Field::Year => &mut year,
                };
                if slot.is_some_and(|it| it != parsed) {
                    return None;
                }
                *slot = Some(parsed);
            }
        }
    }
    if pos != chars.len() {
        return None;
    }
    let year = i16::try_from(year?).ok()?;
    let month = i8::try_from(month?).ok()?;
    let day = i8::try_from(day?).ok()?;
    Date::new(year, month, day).ok()
}

/// Элементы шаблона [pattern]; буква вне `d`, `M`, `u` или недопустимое их число — `None`.
fn date_pattern(pattern: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            i += 1;
            if chars.get(i) == Some(&'\'') {
                tokens.push(Token::Literal('\''));
                i += 1;
                continue;
            }
            loop {
                match chars.get(i) {
                    None => return None,
                    Some('\'') if chars.get(i + 1) == Some(&'\'') => {
                        tokens.push(Token::Literal('\''));
                        i += 2;
                    }
                    Some('\'') => break,
                    Some(&c) => {
                        tokens.push(Token::Literal(c));
                        i += 1;
                    }
                }
            }
            i += 1;
            continue;
        }
        if !c.is_ascii_alphabetic() {
            if matches!(c, '[' | ']' | '{' | '}' | '#') {
                return None;
            }
            tokens.push(Token::Literal(c));
            i += 1;
            continue;
        }
        let count = chars[i..].iter().take_while(|it| **it == c).count();
        i += count;
        let number = |field, min, max| Number {
            field,
            min,
            max,
            reduced: false,
            exact: false,
        };
        tokens.push(Token::Number(match (c, count) {
            ('d', 1) => number(Field::Day, 1, 19),
            ('d', 2) => number(Field::Day, 2, 2),
            ('M', 1) => number(Field::Month, 1, 19),
            ('M', 2) => number(Field::Month, 2, 2),
            ('u', 2) => Number {
                reduced: true,
                ..number(Field::Year, 2, 2)
            },
            ('u', 1 | 3) => number(Field::Year, count, 19),
            ('u', _) => Number {
                exact: true,
                ..number(Field::Year, count, 19)
            },
            _ => return None,
        }));
    }
    Some(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i16, m: i8, d: i8) -> Option<Date> {
        Some(Date::new(y, m, d).unwrap())
    }

    #[test]
    fn name_is_trimmed_and_not_blank() {
        assert_eq!(
            parse_name(Some("  Иванов И  ")).unwrap().as_str(),
            "Иванов И"
        );
        assert!(parse_name(Some("   ")).is_err());
        assert!(parse_name(Some("")).is_err());
        assert!(parse_name(None).is_err());
    }

    #[test]
    fn blank_date_is_none() {
        assert_eq!(parse_date(Some(""), None), Ok(None));
        assert_eq!(parse_date(Some("   "), None), Ok(None));
        assert_eq!(parse_date(None, None), Ok(None));
    }

    #[test]
    fn date_recognizes_common_formats() {
        let expected = Ok(date(2019, 11, 15));
        assert_eq!(parse_date(Some("15.11.2019"), None), expected);
        assert_eq!(parse_date(Some("2019-11-15"), None), expected);
        assert_eq!(parse_date(Some("15/11/2019"), None), expected);
        assert_eq!(parse_date(Some("15-11-2019"), None), expected);
        assert_eq!(parse_date(Some("5.3.2019"), None), Ok(date(2019, 3, 5)));
    }

    #[test]
    fn date_uses_custom_pattern() {
        assert_eq!(
            parse_date(Some("11/15/2019"), Some("MM/dd/yyyy")),
            Ok(date(2019, 11, 15))
        );
        assert_eq!(
            parse_date(Some("15112019"), Some("ddMMyyyy")),
            Ok(date(2019, 11, 15))
        );
        assert_eq!(
            parse_date(Some("20191115"), Some("yyyyMMdd")),
            Ok(date(2019, 11, 15))
        );
        assert_eq!(
            parse_date(Some("15.11.19"), Some("dd.MM.yy")),
            Ok(date(2019, 11, 15))
        );
        assert_eq!(
            parse_date(Some("15 г. 11.2019"), Some("dd 'г.' MM.yyyy")),
            Ok(date(2019, 11, 15))
        );
    }

    #[test]
    fn invalid_date_is_error() {
        assert_eq!(
            parse_date(Some("не дата"), None),
            Err("INVALID_DATE: не дата".into())
        );
        assert!(parse_date(Some("11/15/2019"), Some("dd.MM.yyyy")).is_err());
        assert!(parse_date(Some("15.11.19"), Some("dd.MM.yyyy")).is_err());
        assert!(parse_date(Some("15.11.2019"), Some("dd.MMM.yyyy")).is_err());
        assert!(parse_date(Some("15.11"), Some("dd.MM")).is_err());
    }

    #[test]
    fn date_does_not_clamp_missing_day() {
        assert!(parse_date(Some("31.02.2011"), Some("dd.MM.yyyy")).is_err());
        assert!(parse_date(Some("29.02.2023"), None).is_err());
        assert_eq!(parse_date(Some("29.02.2024"), None), Ok(date(2024, 2, 29)));
    }

    #[test]
    fn decimal_formats() {
        assert_eq!(parse_decimal(Some("3056.00")), Ok(Some(3056.0)));
        assert_eq!(parse_decimal(Some("3056,50")), Ok(Some(3056.5)));
        assert_eq!(parse_decimal(Some("1 234,5")), Ok(Some(1234.5)));
        assert_eq!(parse_decimal(Some("-266.00")), Ok(Some(-266.0)));
    }

    #[test]
    fn blank_decimal_is_none_and_garbage_is_error() {
        assert_eq!(parse_decimal(Some("")), Ok(None));
        assert_eq!(parse_decimal(None), Ok(None));
        assert!(parse_decimal(Some("abc")).is_err());
        assert!(parse_decimal(Some("NaN")).is_err());
    }

    #[test]
    fn blank_gender_is_none_without_mapping() {
        let empty = |_: &str| -> Option<Gender> { panic!("маппинг не нужен") };
        assert_eq!(parse_gender(Some(""), empty), Ok(None));
        assert_eq!(parse_gender(None, empty), Ok(None));
        assert_eq!(parse_gender(Some("   "), empty), Ok(None));
    }

    #[test]
    fn gender_from_user_mapping() {
        let mapping = |raw: &str| match raw {
            "Мужской" => Some(Gender::Male),
            "Женский" => Some(Gender::Female),
            _ => None,
        };
        assert_eq!(
            parse_gender(Some("Мужской"), mapping),
            Ok(Some(Gender::Male))
        );
        assert_eq!(
            parse_gender(Some(" Женский "), mapping),
            Ok(Some(Gender::Female))
        );
        assert_eq!(
            parse_gender(Some("男"), mapping),
            Err("UNMAPPED_GENDER_VALUE: 男".into())
        );
    }

    #[test]
    fn money_keeps_minor_units_exactly() {
        let rub = |raw: &str| parse_money(Some(raw), Currency::Rub).unwrap().unwrap();
        assert_eq!(rub("1.15"), Money::new(115, Currency::Rub));
        assert_eq!(rub("0,29"), Money::new(29, Currency::Rub));
        assert_eq!(rub("-10,5"), Money::new(-1050, Currency::Rub));
        assert_eq!(rub("1 200,50"), Money::new(120_050, Currency::Rub));
        assert_eq!(rub("1\u{A0}200,50"), Money::new(120_050, Currency::Rub));
        assert_eq!(rub("+300"), Money::new(30_000, Currency::Rub));
        assert_eq!(rub(".5"), Money::new(50, Currency::Rub));
    }

    #[test]
    fn blank_money_is_none_and_garbage_is_error() {
        assert_eq!(parse_money(Some("  "), Currency::Rub), Ok(None));
        assert_eq!(parse_money(None, Currency::Rub), Ok(None));
        assert_eq!(
            parse_money(Some("1,005"), Currency::Rub),
            Err("TOO_MANY_FRACTION_DIGITS: 1,005".into())
        );
        ["abc", "-", "1.2.3", "99999999999999999999", "+-1", "1e3"]
            .iter()
            .for_each(|raw| {
                assert_eq!(
                    parse_money(Some(raw), Currency::Rub),
                    Err(format!("INVALID_DECIMAL: {raw}"))
                );
            });
    }
}
