//! Периоды дат — аналог `core/DateRange.kt` и `core/time/Validity.kt`.

use std::fmt;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::errors::AppError;
use crate::time::LocalDate;

/// Диапазон дат, включительно с обеих сторон; пересечение года допустимо (29 дек — 5 янв для дней рождения).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DateRange {
    /// Начало диапазона (включительно).
    #[serde(with = "crate::time::date")]
    pub from: Date,
    /// Конец диапазона (включительно).
    #[serde(with = "crate::time::date")]
    pub to: Date,
}

/// Период действия правила — полуоткрытый интервал `[from, to)`; `to == None` — бессрочно.
///
/// Состояние `to <= from` не выражается: единственная точка создания — [`Validity::of`] (и serde через неё).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "ValidityJson", into = "ValidityJson")]
pub struct Validity {
    from: Date,
    to: Option<Date>,
}

/// JSON-форма периода: `{"from": ..., "to": ...}`.
#[derive(Serialize, Deserialize)]
struct ValidityJson {
    from: LocalDate,
    #[serde(default)]
    to: Option<LocalDate>,
}

impl Validity {
    /// Период `[from, to)`; [to] не позже [from] — ошибка `INVALID_VALIDITY`.
    pub fn of(from: Date, to: Option<Date>) -> Result<Self, AppError> {
        crate::ensure!(
            to.is_none_or(|to| to > from),
            "INVALID_VALIDITY",
            "Дата окончания периода действия должна быть строго позже даты начала"
        );
        Ok(Self { from, to })
    }

    /// Дата начала действия, включительно.
    pub fn from(self) -> Date {
        self.from
    }

    /// Дата окончания действия, исключительно; `None` — бессрочно.
    pub fn to(self) -> Option<Date> {
        self.to
    }

    /// Действует ли правило на [date].
    pub fn contains(self, date: Date) -> bool {
        date >= self.from && self.to.is_none_or(|to| date < to)
    }

    /// Период, закрытый датой [date]; [date] не позже начала — ошибка `INVALID_VALIDITY`.
    pub fn closed_at(self, date: Date) -> Result<Self, AppError> {
        Self::of(self.from, Some(date))
    }
}

impl TryFrom<ValidityJson> for Validity {
    type Error = AppError;

    fn try_from(value: ValidityJson) -> Result<Self, Self::Error> {
        Self::of(value.from.0, value.to.map(|to| to.0))
    }
}

impl From<Validity> for ValidityJson {
    fn from(value: Validity) -> Self {
        Self {
            from: LocalDate(value.from),
            to: value.to.map(LocalDate),
        }
    }
}

impl fmt::Display for Validity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to {
            Some(to) => write!(f, "[{}, {to})", self.from),
            None => write!(f, "[{}, ∞)", self.from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const MARCH1: Date = date(2026, 3, 1);
    const JUNE1: Date = date(2026, 6, 1);

    #[test]
    fn creates_bounded_and_open_periods() {
        let validity = Validity::of(MARCH1, Some(JUNE1)).unwrap();
        assert_eq!((validity.from(), validity.to()), (MARCH1, Some(JUNE1)));
        assert_eq!(Validity::of(MARCH1, None).unwrap().to(), None);
    }

    #[test]
    fn rejects_degenerate_and_reversed_periods() {
        assert_eq!(
            Validity::of(MARCH1, Some(MARCH1)).unwrap_err().code(),
            "INVALID_VALIDITY"
        );
        assert_eq!(
            Validity::of(JUNE1, Some(MARCH1)).unwrap_err().code(),
            "INVALID_VALIDITY"
        );
    }

    #[test]
    fn start_is_inside_end_is_outside() {
        let validity = Validity::of(MARCH1, Some(JUNE1)).unwrap();
        assert!(validity.contains(MARCH1));
        assert!(validity.contains(date(2026, 5, 31)));
        assert!(!validity.contains(JUNE1));
        assert!(!validity.contains(date(2026, 2, 28)));

        let open = Validity::of(MARCH1, None).unwrap();
        assert!(open.contains(date(2099, 1, 1)));
        assert!(!open.contains(date(2026, 2, 28)));
    }

    #[test]
    fn closed_at_closes_open_period() {
        let open = Validity::of(MARCH1, None).unwrap();
        assert_eq!(open.closed_at(JUNE1).unwrap().to(), Some(JUNE1));
        assert!(open.closed_at(MARCH1).is_err());
    }

    #[test]
    fn json_round_trip_and_invariant_on_read() {
        let validity = Validity::of(MARCH1, Some(JUNE1)).unwrap();
        let json = serde_json::to_string(&validity).unwrap();
        assert_eq!(json, r#"{"from":"2026-03-01","to":"2026-06-01"}"#);
        assert_eq!(serde_json::from_str::<Validity>(&json).unwrap(), validity);
        assert_eq!(
            serde_json::to_string(&Validity::of(MARCH1, None).unwrap()).unwrap(),
            r#"{"from":"2026-03-01","to":null}"#
        );
        assert!(
            serde_json::from_str::<Validity>(r#"{"from":"2026-03-01","to":"2026-03-01"}"#).is_err()
        );
        assert_eq!(
            serde_json::from_str::<Validity>(r#"{"from":"2026-03-01"}"#)
                .unwrap()
                .to(),
            None
        );
    }

    #[test]
    fn date_range_json() {
        let range = DateRange {
            from: date(2026, 12, 29),
            to: date(2027, 1, 5),
        };
        assert_eq!(
            serde_json::to_string(&range).unwrap(),
            r#"{"from":"2026-12-29","to":"2027-01-05"}"#
        );
    }
}
