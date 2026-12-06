//! Даты и время в JSON и параметрах запроса — строго в форматах kotlinx-datetime, как `serverJson`.
//!
//! serde jiff принимает больше, чем Kotlin (`2026-03-01T10:00` как дату, `20260301`, пояса в скобках),
//! и пишет иначе (`10:00:00` вместо `10:00`). Типы спеки `LocalDate`, `LocalTime` и `Instant`
//! (`typespec/bindings/rust.tsp`) — обёртки над jiff с разбором и записью Kotlin; поля `core` с датой jiff
//! подключают те же правила через `#[serde(with = "crate::time::date")]`.
//!
//! Форматы (проверены по Kotlin — `api/tests/fixtures/kotlin_json.json`):
//! - дата — `YYYY-MM-DD`, год из пяти и более цифр только со знаком; запись — четыре цифры года;
//! - время — `HH:MM[:SS[.F{1,9}]]`; запись — без секунд, если они и доли нулевые, доли группами по три цифры;
//! - момент — дата, `T` или `t`, `HH:MM:SS[.F{1,9}]` и смещение `Z`, `z`, `±HH`, `±HH:MM` или `±HH:MM:SS`
//!   (не больше 18 часов); запись — в UTC с `Z`, секунды всегда, доли группами по три цифры.
//!
//! Годы вне диапазона jiff (±9999), которые Kotlin принимает со знаком (`+10000-01-01`), отклоняются.

use std::fmt;
use std::str::FromStr;

use jiff::civil;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Строка не в формате kotlinx-datetime.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid {kind}: {input:?}")]
pub struct ParseError {
    /// Что разбиралось: дата, время или момент.
    kind: &'static str,
    /// Исходная строка.
    input: String,
}

/// Объявляет обёртку над типом jiff с разбором [`FromStr`] и записью [`fmt::Display`] в формате Kotlin.
macro_rules! kotlin_time {
    ($(#[$doc:meta])* $name:ident($inner:ty)) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub $inner);

        impl From<$inner> for $name {
            fn from(value: $inner) -> Self {
                Self(value)
            }
        }

        impl From<$name> for $inner {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
                raw.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

kotlin_time! {
    /// Календарная дата без пояса — `LocalDate` спеки и kotlinx-datetime.
    LocalDate(civil::Date)
}

kotlin_time! {
    /// Время суток без пояса — `LocalTime` спеки и kotlinx-datetime.
    LocalTime(civil::Time)
}

kotlin_time! {
    /// Момент времени — `Instant` спеки и `kotlin.time.Instant`.
    Instant(jiff::Timestamp)
}

/// Разбор строки по шаблону: позиция и чтение цифр и символов.
struct Cursor<'a> {
    /// Разбираемые байты.
    bytes: &'a [u8],
    /// Текущая позиция.
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    /// Пропускает байт [byte], если он следующий.
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.bytes.get(self.pos) == Some(&byte);
        if found {
            self.pos += 1;
        }
        found
    }

    /// Следующий байт, если он из [options].
    fn eat_any(&mut self, options: &[u8]) -> Option<u8> {
        let byte = *self.bytes.get(self.pos)?;
        if !options.contains(&byte) {
            return None;
        }
        self.pos += 1;
        Some(byte)
    }

    /// Ровно [count] цифр числом.
    fn digits(&mut self, count: usize) -> Option<i64> {
        let end = self.pos.checked_add(count)?;
        let slice = self.bytes.get(self.pos..end)?;
        let value = slice.iter().try_fold(0i64, |acc, &b| {
            b.is_ascii_digit().then(|| acc * 10 + i64::from(b - b'0'))
        })?;
        self.pos = end;
        Some(value)
    }

    /// Все цифры подряд: значение и количество.
    fn run(&mut self) -> (i64, usize) {
        let start = self.pos;
        let mut value = 0i64;
        while let Some(&b) = self.bytes.get(self.pos).filter(|b| b.is_ascii_digit()) {
            value = value.saturating_mul(10).saturating_add(i64::from(b - b'0'));
            self.pos += 1;
        }
        (value, self.pos - start)
    }

    fn done(&self) -> bool {
        self.pos == self.bytes.len()
    }

    /// Дата `[±]YYYY-MM-DD`: год из пяти и более цифр — только со знаком, плюс — только у такого года.
    fn date(&mut self) -> Option<civil::Date> {
        let sign = self.eat_any(b"+-");
        let (year, len) = self.run();
        let valid_len = match sign {
            None => len == 4,
            Some(b'+') => len > 4,
            Some(_) => len >= 4,
        };
        if !valid_len || !self.eat(b'-') {
            return None;
        }
        let year = if sign == Some(b'-') { -year } else { year };
        let month = self.digits(2)?;
        if !self.eat(b'-') {
            return None;
        }
        let day = self.digits(2)?;
        civil::Date::new(
            i16::try_from(year).ok()?,
            i8::try_from(month).ok()?,
            i8::try_from(day).ok()?,
        )
        .ok()
    }

    /// Время `HH:MM[:SS[.F{1,9}]]`; секунды обязательны, если [seconds_required].
    fn time(&mut self, seconds_required: bool) -> Option<civil::Time> {
        let hour = self.digits(2)?;
        if !self.eat(b':') {
            return None;
        }
        let minute = self.digits(2)?;
        let (mut second, mut nanos) = (0, 0);
        if self.eat(b':') {
            second = self.digits(2)?;
            if self.eat(b'.') {
                let (fraction, len) = self.run();
                if !(1..=9).contains(&len) {
                    return None;
                }
                nanos = fraction * 10i64.pow(u32::try_from(9 - len).ok()?);
            }
        } else if seconds_required {
            return None;
        }
        civil::Time::new(
            i8::try_from(hour).ok()?,
            i8::try_from(minute).ok()?,
            i8::try_from(second).ok()?,
            i32::try_from(nanos).ok()?,
        )
        .ok()
    }

    /// Смещение `Z`, `z`, `±HH`, `±HH:MM` или `±HH:MM:SS` в секундах, не больше 18 часов.
    fn offset(&mut self) -> Option<i32> {
        if self.eat_any(b"Zz").is_some() {
            return Some(0);
        }
        let sign = if self.eat_any(b"+-")? == b'-' { -1 } else { 1 };
        let hours = self.digits(2)?;
        let mut minutes = 0;
        let mut seconds = 0;
        if self.eat(b':') {
            minutes = self.digits(2)?;
            if self.eat(b':') {
                seconds = self.digits(2)?;
            }
        }
        if minutes > 59 || seconds > 59 {
            return None;
        }
        let total = hours * 3600 + minutes * 60 + seconds;
        let total = i32::try_from(total)
            .ok()
            .filter(|total| *total <= 18 * 3600)?;
        Some(sign * total)
    }
}

/// Доли секунды группами по три цифры, как Kotlin: `.5` → `.500`, `.1234` → `.123400`.
fn write_fraction(f: &mut fmt::Formatter<'_>, nanos: i32) -> fmt::Result {
    match nanos {
        0 => Ok(()),
        n if n % 1_000_000 == 0 => write!(f, ".{:03}", n / 1_000_000),
        n if n % 1_000 == 0 => write!(f, ".{:06}", n / 1_000),
        n => write!(f, ".{n:09}"),
    }
}

/// Дата как Kotlin `LocalDate.toString()`: четыре цифры года, отрицательный — со знаком минус.
fn write_date(f: &mut fmt::Formatter<'_>, date: civil::Date) -> fmt::Result {
    let year = date.year();
    let sign = if year < 0 { "-" } else { "" };
    write!(
        f,
        "{sign}{:04}-{:02}-{:02}",
        year.unsigned_abs(),
        date.month(),
        date.day()
    )
}

impl FromStr for LocalDate {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut cursor = Cursor::new(input);
        cursor
            .date()
            .filter(|_| cursor.done())
            .map(Self)
            .ok_or_else(|| ParseError {
                kind: "date",
                input: input.to_owned(),
            })
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_date(f, self.0)
    }
}

impl FromStr for LocalTime {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let mut cursor = Cursor::new(input);
        cursor
            .time(false)
            .filter(|_| cursor.done())
            .map(Self)
            .ok_or_else(|| ParseError {
                kind: "time",
                input: input.to_owned(),
            })
    }
}

impl fmt::Display for LocalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let time = self.0;
        write!(f, "{:02}:{:02}", time.hour(), time.minute())?;
        if time.second() == 0 && time.subsec_nanosecond() == 0 {
            return Ok(());
        }
        write!(f, ":{:02}", time.second())?;
        write_fraction(f, time.subsec_nanosecond())
    }
}

impl FromStr for Instant {
    type Err = ParseError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let parse = || {
            let mut cursor = Cursor::new(input);
            let date = cursor.date()?;
            cursor.eat_any(b"Tt")?;
            let time = cursor.time(true)?;
            let offset = jiff::tz::Offset::from_seconds(cursor.offset()?).ok()?;
            if !cursor.done() {
                return None;
            }
            offset.to_timestamp(date.to_datetime(time)).ok()
        };
        parse().map(Self).ok_or_else(|| ParseError {
            kind: "instant",
            input: input.to_owned(),
        })
    }
}

impl fmt::Display for Instant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let utc = jiff::tz::Offset::UTC.to_datetime(self.0);
        write_date(f, utc.date())?;
        write!(
            f,
            "T{:02}:{:02}:{:02}",
            utc.hour(),
            utc.minute(),
            utc.second()
        )?;
        write_fraction(f, utc.subsec_nanosecond())?;
        f.write_str("Z")
    }
}

/// serde для поля с датой jiff в формате Kotlin: `#[serde(with = "crate::time::date")]`.
pub mod date {
    use jiff::civil::Date;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::LocalDate;

    /// Пишет дату [value] как Kotlin.
    pub fn serialize<S: Serializer>(value: &Date, serializer: S) -> Result<S::Ok, S::Error> {
        LocalDate(*value).serialize(serializer)
    }

    /// Читает дату строго в формате Kotlin.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Date, D::Error> {
        LocalDate::deserialize(deserializer).map(|date| date.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_round_trip_and_rejects() {
        assert_eq!(
            "2024-02-29".parse::<LocalDate>().unwrap().to_string(),
            "2024-02-29"
        );
        assert_eq!(
            "-0001-01-01".parse::<LocalDate>().unwrap().to_string(),
            "-0001-01-01"
        );
        for bad in [
            "2026-02-29",
            "+2026-03-01",
            "20260301",
            "2026-03-01T10:00",
            "2026-3-1",
        ] {
            assert!(bad.parse::<LocalDate>().is_err(), "{bad}");
        }
    }

    #[test]
    fn time_writes_like_kotlin() {
        let cases = [
            ("10:00:00", "10:00"),
            ("10:00:00.5", "10:00:00.500"),
            ("10:00:00.1234", "10:00:00.123400"),
            ("23:59:59.999999999", "23:59:59.999999999"),
        ];
        for (input, output) in cases {
            assert_eq!(input.parse::<LocalTime>().unwrap().to_string(), output);
        }
        assert!("24:00".parse::<LocalTime>().is_err());
    }

    #[test]
    fn instant_normalizes_offset_to_utc() {
        assert_eq!(
            "2026-03-01T10:00:00+03:00:30"
                .parse::<Instant>()
                .unwrap()
                .to_string(),
            "2026-03-01T06:59:30Z"
        );
        assert!("2026-03-01T10:00:00+19:00".parse::<Instant>().is_err());
        assert!("2026-03-01T10:00Z".parse::<Instant>().is_err());
    }
}
