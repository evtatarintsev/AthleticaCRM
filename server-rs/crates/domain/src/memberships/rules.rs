//! Правила абонемента без БД — аналог `MembershipRules.kt`: срок, активация, заморозка, правила выдачи.

use athletica_core::auth::Actor;
use athletica_core::enums::{ActivationMode, CloseMode, DurationUnit, FreezeStatus};
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, GroupId};
use athletica_core::values::is_kotlin_whitespace;
use i18n::Text;
use i18n::memberships::{
    MEMBERSHIP_DEADLINE_BEFORE_ISSUE, MEMBERSHIP_FREEZE_AFTER_END, MEMBERSHIP_FREEZE_IN_PAST,
    MEMBERSHIP_FREEZE_PERIOD_INVALID, MEMBERSHIP_FREEZE_REASON_REQUIRED,
    MEMBERSHIP_GROUPS_REQUIRED, MEMBERSHIP_UNLIMITED_CLOSE_ON_LAST_SESSION,
};
use jiff::ToSpan;
use jiff::civil::Date;

/// Срок действия абонемента: [`Self::value`] [`Self::unit`] (`MembershipDuration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MembershipDuration {
    /// Числовое значение срока, положительное.
    pub value: i32,
    /// Единица срока.
    pub unit: DurationUnit,
}

impl MembershipDuration {
    /// Дата окончания срока, начавшегося [start] (последний день включительно): в днях — `start + N − 1`;
    /// в месяцах — `target = start + N месяцев`, и если числа [start] в целевом месяце нет (дата обрезана до
    /// конца месяца), окончание — `target`, иначе `target − 1 день`.
    pub fn end_date_from(self, start: Date) -> Date {
        match self.unit {
            DurationUnit::Days => start
                .saturating_add(i64::from(self.value).days())
                .saturating_sub(1.day()),
            DurationUnit::Months => {
                let target = start.saturating_add(i64::from(self.value).months());
                if target.day() < start.day() {
                    target
                } else {
                    target.saturating_sub(1.day())
                }
            }
        }
    }
}

/// Режим активации, заданный при выдаче, с его датами (`Activation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// Сразу при выдаче.
    Immediate,
    /// С даты; она же дата начала.
    OnDate(Date),
    /// Первым посещением; необязательная крайняя дата активации.
    OnFirstVisit(Option<Date>),
}

impl Activation {
    /// Режим активации.
    pub fn mode(self) -> ActivationMode {
        match self {
            Self::Immediate => ActivationMode::Immediate,
            Self::OnDate(_) => ActivationMode::OnDate,
            Self::OnFirstVisit(_) => ActivationMode::OnFirstVisit,
        }
    }

    /// Дата активации режима «с даты».
    pub fn activate_on(self) -> Option<Date> {
        match self {
            Self::OnDate(date) => Some(date),
            _ => None,
        }
    }

    /// Крайняя дата режима «при первом посещении».
    pub fn deadline(self) -> Option<Date> {
        match self {
            Self::OnFirstVisit(deadline) => deadline,
            _ => None,
        }
    }
}

/// Заморозка активного абонемента: период [`Self::start`]..[`Self::end`] включительно (`MembershipFreeze`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipFreeze {
    /// Первый день.
    pub start: Date,
    /// Последний день включительно.
    pub end: Date,
    /// Причина.
    pub reason: String,
    /// Оформивший сотрудник; `None`, если он удалён или заморозку оформила система.
    pub frozen_by: Option<EmployeeId>,
}

impl MembershipFreeze {
    /// Длина периода в днях включительно.
    pub fn days(&self) -> i32 {
        days_until(self.start, self.end) + 1
    }

    /// Состояние на дату [today]; `None` — заморозка закончилась.
    pub fn status_at(&self, today: Date) -> Option<FreezeStatus> {
        if today > self.end {
            None
        } else if today < self.start {
            Some(FreezeStatus::Scheduled)
        } else {
            Some(FreezeStatus::Active)
        }
    }

    /// Попадает ли [date] в период.
    pub fn covers(&self, date: Date) -> bool {
        self.start <= date && date <= self.end
    }

    /// Неиспользованные дни при снятии в день [day]: с [day] (не раньше начала) по конец включительно; 0, если
    /// [day] позже конца.
    pub fn unused_days_from(&self, day: Date) -> i32 {
        (days_until(day.max(self.start), self.end) + 1).max(0)
    }
}

/// Число дней от [from] до [to] (`daysUntil`).
pub(crate) fn days_until(from: Date, to: Date) -> i32 {
    (to - from).get_days()
}

/// Ошибка с кодом [code] и текстом [text] на языке [actor].
pub(crate) fn error(actor: Actor<'_>, code: &str, text: Text) -> AppError {
    AppError::domain(code, text.get(actor.lang()))
}

/// Ошибка периода заморозки [start]..[end] с причиной [reason] абонемента с окончанием [end_date] при
/// сегодняшней дате [today] (`freezePeriodError`); `None` — период допустим.
pub fn freeze_period_error(
    actor: Actor<'_>,
    start: Date,
    end: Date,
    reason: &str,
    end_date: Date,
    today: Date,
) -> Option<AppError> {
    if reason.chars().all(is_kotlin_whitespace) {
        Some(error(
            actor,
            "FREEZE_REASON_REQUIRED",
            MEMBERSHIP_FREEZE_REASON_REQUIRED,
        ))
    } else if end < start {
        Some(error(
            actor,
            "FREEZE_PERIOD_INVALID",
            MEMBERSHIP_FREEZE_PERIOD_INVALID,
        ))
    } else if start < today {
        Some(error(actor, "FREEZE_IN_PAST", MEMBERSHIP_FREEZE_IN_PAST))
    } else if start > end_date {
        Some(error(
            actor,
            "FREEZE_AFTER_END",
            MEMBERSHIP_FREEZE_AFTER_END,
        ))
    } else {
        None
    }
}

/// Начальное состояние выдаваемого абонемента (`IssueOutcome`): активный с датой начала или `None` —
/// неактивирован.
pub type IssueOutcome = Option<Date>;

/// Правила выдачи (`issueOutcome`): хотя бы одна группа; «при списании последнего» недопустим для безлимита
/// ([sessions] `None`); крайняя дата первого посещения не раньше [issued_on]; «сразу» активирует с [issued_on],
/// «с даты» не позже [issued_on] — с этой даты.
pub fn issue_outcome(
    actor: Actor<'_>,
    activation: Activation,
    close_mode: CloseMode,
    sessions: Option<i32>,
    group_ids: &[GroupId],
    issued_on: Date,
) -> Result<IssueOutcome, AppError> {
    athletica_core::ensure!(
        !group_ids.is_empty(),
        error(
            actor,
            "MEMBERSHIP_GROUPS_REQUIRED",
            MEMBERSHIP_GROUPS_REQUIRED
        )
    );
    athletica_core::ensure!(
        !(close_mode == CloseMode::OnLastSession && sessions.is_none()),
        error(
            actor,
            "UNLIMITED_CLOSE_ON_LAST_SESSION",
            MEMBERSHIP_UNLIMITED_CLOSE_ON_LAST_SESSION
        )
    );
    Ok(match activation {
        Activation::Immediate => Some(issued_on),
        Activation::OnDate(date) => (date <= issued_on).then_some(date),
        Activation::OnFirstVisit(deadline) => {
            athletica_core::ensure!(
                deadline.is_none_or(|it| it >= issued_on),
                error(
                    actor,
                    "ACTIVATION_DEADLINE_BEFORE_ISSUE",
                    MEMBERSHIP_DEADLINE_BEFORE_ISSUE
                )
            );
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::auth::Actor;
    use athletica_core::ids::OrgId;
    use athletica_core::testing::employee_ctx;
    use jiff::civil::date;

    fn months(n: i32) -> MembershipDuration {
        MembershipDuration {
            value: n,
            unit: DurationUnit::Months,
        }
    }

    #[test]
    fn one_day_term_ends_on_start() {
        let days = MembershipDuration {
            value: 1,
            unit: DurationUnit::Days,
        };
        assert_eq!(days.end_date_from(date(2026, 10, 16)), date(2026, 10, 16));
    }

    #[test]
    fn month_term_includes_start_and_end() {
        let cases = [
            ((2026, 10, 16), (2026, 11, 15)),
            ((2026, 2, 1), (2026, 2, 28)),
            ((2026, 3, 1), (2026, 3, 31)),
            ((2026, 5, 1), (2026, 5, 31)),
            ((2026, 3, 31), (2026, 4, 30)),
            ((2026, 1, 31), (2026, 2, 28)),
            ((2028, 1, 31), (2028, 2, 29)),
        ];
        for ((y, m, d), (ey, em, ed)) in cases {
            assert_eq!(months(1).end_date_from(date(y, m, d)), date(ey, em, ed));
        }
        assert_eq!(
            months(12).end_date_from(date(2028, 2, 29)),
            date(2029, 2, 28)
        );
    }

    #[test]
    fn issue_rules() {
        let ctx = employee_ctx(OrgId::generate());
        let actor = Actor::Employee(&ctx);
        let groups = [GroupId::generate()];
        let issued = date(2026, 10, 16);
        let outcome = |activation, close, sessions| {
            issue_outcome(actor, activation, close, sessions, &groups, issued)
        };
        assert_eq!(
            outcome(Activation::Immediate, CloseMode::Manual, Some(8)).unwrap(),
            Some(issued)
        );
        let past = date(2026, 10, 10);
        assert_eq!(
            outcome(Activation::OnDate(past), CloseMode::Manual, Some(8)).unwrap(),
            Some(past)
        );
        assert_eq!(
            outcome(Activation::OnDate(issued), CloseMode::Manual, Some(8)).unwrap(),
            Some(issued)
        );
        let future = date(2026, 10, 20);
        assert_eq!(
            outcome(Activation::OnDate(future), CloseMode::Manual, Some(8)).unwrap(),
            None
        );
        let early = outcome(
            Activation::OnFirstVisit(Some(past)),
            CloseMode::Manual,
            Some(8),
        );
        assert_eq!(
            early.unwrap_err().code(),
            "ACTIVATION_DEADLINE_BEFORE_ISSUE"
        );
        assert_eq!(
            outcome(
                Activation::OnFirstVisit(Some(issued)),
                CloseMode::Manual,
                Some(8)
            )
            .unwrap(),
            None
        );
        let unlimited = outcome(Activation::Immediate, CloseMode::OnLastSession, None);
        assert_eq!(
            unlimited.unwrap_err().code(),
            "UNLIMITED_CLOSE_ON_LAST_SESSION"
        );
        let no_groups = issue_outcome(
            actor,
            Activation::Immediate,
            CloseMode::Manual,
            None,
            &[],
            issued,
        );
        assert_eq!(no_groups.unwrap_err().code(), "MEMBERSHIP_GROUPS_REQUIRED");
    }

    #[test]
    fn freeze_status_and_unused_days() {
        let freeze = MembershipFreeze {
            start: date(2026, 11, 1),
            end: date(2026, 11, 21),
            reason: "отпуск".into(),
            frozen_by: None,
        };
        assert_eq!(freeze.days(), 21);
        assert_eq!(
            freeze.status_at(date(2026, 10, 31)),
            Some(FreezeStatus::Scheduled)
        );
        assert_eq!(
            freeze.status_at(date(2026, 11, 21)),
            Some(FreezeStatus::Active)
        );
        assert_eq!(freeze.status_at(date(2026, 11, 22)), None);
        assert_eq!(freeze.unused_days_from(date(2026, 11, 15)), 7);
        assert_eq!(freeze.unused_days_from(date(2026, 11, 1)), 21);
        assert_eq!(freeze.unused_days_from(date(2026, 10, 20)), 21);
        assert_eq!(freeze.unused_days_from(date(2026, 11, 22)), 0);
    }
}
