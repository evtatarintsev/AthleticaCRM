//! Выводимые на дату свойства активного абонемента — аналог `core/subscription/ActiveStatus.kt`, и правило
//! подбора абонемента для списания — аналог `storage/sql/MembershipCandidateSql.kt`.

use jiff::civil::Date;

use crate::enums::{EndingSoonReason, TermPosition};

/// Свойства активного абонемента на дату; не хранятся.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveStatus {
    /// Положение даты относительно срока.
    pub term_position: TermPosition,
    /// Причины признака «заканчивается» в порядке объявления; пусто — не заканчивается.
    pub ending_soon: Vec<EndingSoonReason>,
    /// «К закрытию»: срок вышел или занятия закончились.
    pub close_pending: bool,
}

impl ActiveStatus {
    /// Порог «заканчивается по дате»: до даты окончания столько дней или меньше.
    pub const ENDING_SOON_DAYS: i32 = 7;

    /// Порог «заканчивается по занятиям»: остаток ровно столько занятий.
    pub const ENDING_SOON_SESSIONS: i32 = 1;

    /// Свойства абонемента со сроком [start]..[end] (включительно) и остатком [sessions_remaining]
    /// (`None` — безлимит) на дату [date].
    pub fn of(start: Date, end: Date, sessions_remaining: Option<i32>, date: Date) -> Self {
        let term_position = if date < start {
            TermPosition::NotStarted
        } else if date > end {
            TermPosition::Expired
        } else {
            TermPosition::InTerm
        };
        let exhausted = sessions_remaining.is_some_and(|it| it <= 0);
        let mut ending_soon = Vec::new();
        if term_position == TermPosition::InTerm {
            if (end - date).get_days() <= Self::ENDING_SOON_DAYS {
                ending_soon.push(EndingSoonReason::ByDate);
            }
            if sessions_remaining == Some(Self::ENDING_SOON_SESSIONS) {
                ending_soon.push(EndingSoonReason::BySessions);
            }
        }
        Self {
            close_pending: term_position == TermPosition::Expired || exhausted,
            term_position,
            ending_soon,
        }
    }
}

/// Дата окончания абонемента «с даты» `m`, если он активируется датой `m.activate_on`: то же правило
/// включительного срока, что у `MembershipDuration::end_date_from` домена.
const ON_DATE_END: &str = "
    (CASE
         WHEN m.duration_unit = 'DAYS' THEN m.activate_on + (m.duration_value - 1)
         WHEN EXTRACT(DAY FROM m.activate_on + make_interval(months => m.duration_value))
              < EXTRACT(DAY FROM m.activate_on)
             THEN (m.activate_on + make_interval(months => m.duration_value))::date
         ELSE (m.activate_on + make_interval(months => m.duration_value))::date - 1
     END)";

/// Условие «абонемент `m` подходит для списания» (`MembershipCandidateSql.condition`) — одно правило для
/// списания (`domain::memberships::debit_candidate`) и предпросмотра (`read::attendance::debit_preview`).
/// Аргументы — SQL-выражения (параметры `$n` или колонки внешнего запроса): организация [org], клиент
/// [client], группа занятия [group], дата занятия [session_date], сегодняшняя дата организации [today].
///
/// Ступени: 1) активный, дата занятия в сроке; 2) неактивированный «с даты», дата активации наступила, дата
/// занятия в сроке от даты активации; 3) неактивированный «при первом посещении», дата занятия не раньше
/// выдачи и не позже крайней даты. Везде — есть занятия или безлимит.
pub fn candidate_condition(
    org: &str,
    client: &str,
    group: &str,
    session_date: &str,
    today: &str,
) -> String {
    format!(
        "m.org_id = {org}
        AND m.client_id = {client}
        AND EXISTS (SELECT 1 FROM membership_groups mg WHERE mg.membership_id = m.id AND mg.group_id = {group})
        AND (m.sessions_remaining IS NULL OR m.sessions_remaining > 0)
        AND (
            (m.state = 'ACTIVE' AND {session_date} BETWEEN m.start_date AND m.end_date)
            OR (m.state = 'INACTIVE' AND m.activation_mode = 'ON_DATE'
                AND m.activate_on <= {today}
                AND {session_date} BETWEEN m.activate_on AND {ON_DATE_END})
            OR (m.state = 'INACTIVE' AND m.activation_mode = 'ON_FIRST_VISIT'
                AND {session_date} >= m.issued_on
                AND (m.activation_deadline IS NULL OR {session_date} <= m.activation_deadline))
        )"
    )
}

/// Порядок подбора (`MembershipCandidateSql.order`): ступень, замороженный на дату занятия [session_date]
/// последним (закончившаяся к [today] заморозка не учитывается), более ранняя дата окончания, выданный раньше.
pub fn candidate_order(session_date: &str, today: &str) -> String {
    format!(
        "CASE WHEN m.state = 'ACTIVE' THEN 1 WHEN m.activation_mode = 'ON_DATE' THEN 2 ELSE 3 END,
        CASE WHEN m.freeze_end >= {today} AND {session_date} BETWEEN m.freeze_start AND m.freeze_end
             THEN 1 ELSE 0 END,
        CASE WHEN m.state = 'ACTIVE' THEN m.end_date
             WHEN m.activation_mode = 'ON_DATE' THEN {ON_DATE_END} END NULLS LAST,
        m.created_at,
        m.id"
    )
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn status_on_date_like_kotlin() {
        let (start, end) = (date(2026, 11, 1), date(2026, 11, 30));
        let status = ActiveStatus::of(start, end, Some(1), date(2026, 11, 23));
        assert_eq!(status.term_position, TermPosition::InTerm);
        assert_eq!(
            status.ending_soon,
            vec![EndingSoonReason::ByDate, EndingSoonReason::BySessions]
        );
        assert!(!status.close_pending);
        let early = ActiveStatus::of(start, end, Some(1), date(2026, 10, 31));
        assert_eq!(early.term_position, TermPosition::NotStarted);
        assert!(early.ending_soon.is_empty());
        let expired = ActiveStatus::of(start, end, None, date(2026, 12, 1));
        assert_eq!(expired.term_position, TermPosition::Expired);
        assert!(expired.close_pending);
        let exhausted = ActiveStatus::of(start, end, Some(0), date(2026, 11, 2));
        assert!(exhausted.close_pending && exhausted.ending_soon.is_empty());
    }
}
