//! Бизнес-часы — аналог `kotlin.time.Clock` в `Di.clock` и `core/time/TestClock.kt` (design.md, D8).
//!
//! «Сейчас» продукта берётся только из [`Clock`] в `AppState`; системное время вне этого модуля,
//! корня сборки и безопасности запрещает `mise run check-clock-rs`.

use std::sync::atomic::{AtomicI64, Ordering};

use jiff::{SignedDuration, Timestamp};

use crate::errors::AppError;

/// Источник текущего момента.
pub trait Clock: Send + Sync {
    /// Текущий момент.
    fn now(&self) -> Timestamp;
}

/// Системные часы — продакшен.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// Часы стенда e2e: системное время со сдвигом, общим на процесс.
///
/// [`TestClock::set`] переводит часы на момент не раньше текущего, дальше время идёт от него.
#[derive(Debug, Default)]
pub struct TestClock {
    /// Сдвиг от системного времени в наносекундах; только растёт.
    offset_nanos: AtomicI64,
}

impl TestClock {
    /// Часы без сдвига.
    pub fn new() -> Self {
        Self::default()
    }

    /// Переводит часы на момент [target]; момент раньше текущего — ошибка `TEST_CLOCK_BACKWARDS`.
    pub fn set(&self, target: Timestamp) -> Result<(), AppError> {
        let system = Timestamp::now();
        let mut current = self.offset_nanos.load(Ordering::SeqCst);
        loop {
            let now = system + SignedDuration::from_nanos(current);
            crate::ensure!(
                target >= now,
                "TEST_CLOCK_BACKWARDS",
                format!("Время стенда идёт только вперёд: {target} раньше {now}")
            );
            let offset = i64::try_from(target.duration_since(system).as_nanos()).map_err(|_| {
                AppError::domain(
                    "TEST_CLOCK_OUT_OF_RANGE",
                    format!("Время стенда {target} слишком далеко"),
                )
            })?;
            match self.offset_nanos.compare_exchange(
                current,
                offset,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return Ok(()),
                Err(actual) => current = actual,
            }
        }
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        Timestamp::now() + SignedDuration::from_nanos(self.offset_nanos.load(Ordering::SeqCst))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_test_clock_follows_system_time() {
        let clock = TestClock::new();
        let before = Timestamp::now();
        let now = clock.now();
        assert!(now >= before && now <= Timestamp::now());
    }

    #[test]
    fn set_moves_clock_forward_and_time_keeps_going() {
        let clock = TestClock::new();
        let target: Timestamp = "2099-02-01T00:00:00Z".parse().unwrap();
        clock.set(target).unwrap();
        let now = clock.now();
        assert!(
            now >= target && now < target + SignedDuration::from_secs(5),
            "{now}"
        );
        assert!(clock.now() >= now);
    }

    #[test]
    fn set_to_the_past_is_rejected_and_keeps_time() {
        let clock = TestClock::new();
        let target: Timestamp = "2099-02-01T00:00:00Z".parse().unwrap();
        clock.set(target).unwrap();

        let err = clock
            .set("2099-01-31T00:00:00Z".parse().unwrap())
            .unwrap_err();
        assert_eq!(err.code(), "TEST_CLOCK_BACKWARDS");
        assert!(clock.now() >= target);

        let past = clock
            .set("2020-01-01T00:00:00Z".parse().unwrap())
            .unwrap_err();
        assert_eq!(past.code(), "TEST_CLOCK_BACKWARDS");
    }

    #[test]
    fn clock_is_usable_as_trait_object() {
        let clock: std::sync::Arc<dyn Clock> = std::sync::Arc::new(SystemClock);
        assert!(clock.now() > "2026-01-01T00:00:00Z".parse().unwrap());
    }
}
