//! Абонементы клиентов — аналог `domain/memberships` (`Membership`, `DbMembership(s)`, `MembershipTransitions`,
//! `AttendanceDebit`) и `usecases/memberships/MembershipActions`.
//!
//! Абонемент — снимок условий на момент выдачи ([`Terms`]) в одном из состояний [`Membership`]; у каждого
//! состояния — только допустимые переходы: «Неактивирован» → «Активный» → «Закрыт», «Отозван» — из любого
//! нефинального. Переход пишет строку `memberships` guarded-обновлением, запись истории `membership_events` и, для
//! заморозки, разморозки и продления, — журнал аудита в той же транзакции (в Kotlin — декоратор `AuditMemberships`,
//! design.md, D7). Автор — сотрудник запроса или система ([`Actor`]): списания по журналу делает фоновая сверка.
//!
//! Правило подбора абонемента для списания — общее с предпросмотром
//! (`athletica_core::subscription::candidate_condition`).

mod business_process;
mod debit;
mod rules;
#[cfg(test)]
mod tests;

pub use debit::{
    AppliedDebit, DebitKind, MembershipDebit, active_debit, reconcile_debit, repay_debt,
};
pub use rules::{
    Activation, IssueOutcome, MembershipDuration, MembershipFreeze, freeze_period_error,
    issue_outcome,
};

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::{
    ActivationMode, ActivationReason, CloseMode, CloseReason, DurationUnit, FreezeStatus,
    SaleItemKind, UnfreezeReason, db_code, from_db_code,
};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessRunId, BusinessProcessStepId, ClientId, EmployeeId, GroupId, MembershipId,
    SaleId, SaleItemId, TariffPlanId,
};
use athletica_core::money::Money;
use athletica_core::subscription::{ActiveStatus, candidate_condition, candidate_order};
use athletica_core::values::{PositiveInt, kotlin_trim};
use i18n::memberships::{
    MEMBERSHIP_ALREADY_FROZEN, MEMBERSHIP_CHANGED_CONCURRENTLY, MEMBERSHIP_EXTENSION_FROZEN,
    MEMBERSHIP_EXTENSION_NOT_LATER, MEMBERSHIP_EXTENSION_REASON_REQUIRED, MEMBERSHIP_FINAL,
    MEMBERSHIP_GROUP_NOT_FOUND, MEMBERSHIP_HAS_DEBITS, MEMBERSHIP_NOT_ACTIVE, MEMBERSHIP_NOT_FOUND,
    MEMBERSHIP_NOT_FROZEN, MEMBERSHIP_SALE_ITEM_NOT_FOUND, MEMBERSHIP_TARIFF_NOT_FOUND,
};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use sqlx::{PgConnection, Postgres, Transaction};

use crate::audit::{self, AuditAction};
use crate::events::{self, DomainEvent};
use crate::ledger::Ledger;
use crate::sales::{self, SaleLine};
use rules::error;

/// Тип сущности абонемента в журнале аудита.
const AUDIT_ENTITY: &str = "membership";

/// Сколько раз подбор повторяется, если кандидата перехватила параллельная транзакция.
const CANDIDATE_ATTEMPTS: usize = 3;

/// SQL-присваивание, снимающее заморозку строки `memberships`.
const CLEAR_FREEZE: &str =
    "freeze_start = NULL, freeze_end = NULL, freeze_reason = NULL, freeze_by = NULL";

/// Колонки абонемента `m`, из которых собирается [`Membership`] (`SELECT_MEMBERSHIP`).
const SELECT_MEMBERSHIP: &str = "
    SELECT m.id, m.client_id, m.tariff_plan_id, m.name, m.sessions_total, m.sessions_remaining,
           m.start_date, m.end_date, (SELECT i.amount FROM sale_items i WHERE i.id = m.sale_item_id) AS price,
           m.issued_by, m.state, m.activation_mode, m.activate_on, m.activation_deadline, m.duration_value,
           m.duration_unit, m.close_mode, m.issued_on, m.close_notified_at, m.closed_on, m.close_reason,
           m.freeze_start, m.freeze_end, m.freeze_reason, m.freeze_by,
           (SELECT COALESCE(json_agg(json_build_object('id', g.id, 'name', g.name) ORDER BY g.name, g.id), '[]')
              FROM membership_groups mg JOIN groups g ON g.id = mg.group_id
             WHERE mg.membership_id = m.id) AS groups
      FROM memberships m";

/// Группа абонемента с названием на момент чтения (`MembershipGroup`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MembershipGroup {
    /// Идентификатор группы.
    pub id: GroupId,
    /// Название группы.
    pub name: String,
}

/// Условия абонемента, общие для всех состояний (`MembershipTerms`), остаток и режим активации.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms {
    /// Идентификатор абонемента.
    pub id: MembershipId,
    /// Клиент-владелец.
    pub client_id: ClientId,
    /// Тариф-шаблон; `None` — индивидуальный.
    pub tariff_plan_id: Option<TariffPlanId>,
    /// Название на момент выдачи.
    pub name: String,
    /// Всего занятий; `None` — безлимит.
    pub sessions_total: Option<i32>,
    /// Срок действия.
    pub duration: MembershipDuration,
    /// Группы, в которых действует абонемент.
    pub groups: Vec<MembershipGroup>,
    /// Цена позиции продажи.
    pub price: Money,
    /// Режим закрытия.
    pub close_mode: CloseMode,
    /// Дата выдачи в поясе организации.
    pub issued_on: Date,
    /// Выдавший сотрудник; `None` — выдан системой или сотрудник удалён.
    pub issued_by: Option<EmployeeId>,
    /// Режим активации.
    pub activation: Activation,
    /// Остаток занятий; `None` — безлимит.
    pub sessions_remaining: Option<i32>,
}

/// Абонемент в одном из сохранённых состояний.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Membership {
    /// Неактивирован.
    Inactive(InactiveMembership),
    /// Активный.
    Active(ActiveMembership),
    /// Закрыт — финальное.
    Closed(ClosedMembership),
    /// Отозван — финальное.
    Revoked(RevokedMembership),
}

/// Неактивированный абонемент (`InactiveMembership`): режим «с даты» или «при первом посещении», дат нет.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InactiveMembership {
    /// Условия.
    pub terms: Terms,
}

/// Активный абонемент (`ActiveMembership`): по нему списываются занятия.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveMembership {
    /// Условия.
    pub terms: Terms,
    /// Дата начала.
    pub start_date: Date,
    /// Дата окончания включительно.
    pub end_date: Date,
    /// Момент уведомления «к закрытию» в текущем эпизоде.
    pub close_notified_at: Option<Timestamp>,
    /// Сохранённая заморозка; может быть уже закончившейся, пока её не снял планировщик.
    pub freeze: Option<MembershipFreeze>,
}

/// Закрытый абонемент (`ClosedMembership`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedMembership {
    /// Условия.
    pub terms: Terms,
    /// Дата начала.
    pub start_date: Date,
    /// Дата окончания.
    pub end_date: Date,
    /// Дата закрытия.
    pub closed_on: Date,
    /// Причина закрытия.
    pub close_reason: CloseReason,
}

/// Отозванный абонемент (`RevokedMembership`); даты — если был активирован до отзыва.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokedMembership {
    /// Условия.
    pub terms: Terms,
    /// Дата начала.
    pub start_date: Option<Date>,
    /// Дата окончания.
    pub end_date: Option<Date>,
}

/// Параметры выдачи абонемента (`Memberships.issue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueParams {
    /// Идентификатор абонемента.
    pub id: MembershipId,
    /// Клиент.
    pub client_id: ClientId,
    /// Тариф-шаблон.
    pub tariff_plan_id: Option<TariffPlanId>,
    /// Название.
    pub name: String,
    /// Количество занятий; `None` — безлимит.
    pub sessions: Option<PositiveInt>,
    /// Группы абонемента.
    pub group_ids: Vec<GroupId>,
    /// Срок.
    pub duration: MembershipDuration,
    /// Цена.
    pub price: Money,
    /// Режим активации.
    pub activation: Activation,
    /// Режим закрытия.
    pub close_mode: CloseMode,
    /// Дата выдачи.
    pub issued_on: Date,
}

impl Membership {
    /// Условия абонемента.
    pub fn terms(&self) -> &Terms {
        match self {
            Self::Inactive(it) => &it.terms,
            Self::Active(it) => &it.terms,
            Self::Closed(it) => &it.terms,
            Self::Revoked(it) => &it.terms,
        }
    }

    /// Подходит ли абонемент для списания занятия группы [group_id] от [session_date] при сегодняшней дате
    /// [today] (`isDebitCandidate`): перепроверка кандидата после блокировки, то же правило, что
    /// `candidate_condition`.
    pub fn is_debit_candidate(&self, group_id: GroupId, session_date: Date, today: Date) -> bool {
        let terms = self.terms();
        let has_sessions = terms.sessions_remaining.is_none_or(|it| it > 0);
        if !has_sessions || !terms.groups.iter().any(|it| it.id == group_id) {
            return false;
        }
        match (self, terms.activation) {
            (Self::Active(it), _) => it.start_date <= session_date && session_date <= it.end_date,
            (Self::Inactive(_), Activation::OnDate(activate_on)) => {
                activate_on <= today
                    && activate_on <= session_date
                    && session_date <= terms.duration.end_date_from(activate_on)
            }
            (Self::Inactive(_), Activation::OnFirstVisit(deadline)) => {
                session_date >= terms.issued_on && deadline.is_none_or(|it| session_date <= it)
            }
            _ => false,
        }
    }

    /// Закрывает активный абонемент вручную датой [today] (`closeManually`).
    pub async fn close_manually(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        today: Date,
    ) -> Result<ClosedMembership, AppError> {
        self.active_for_transition(actor)?
            .close(actor, tx, CloseReason::Manual, today)
            .await
    }

    /// Отзывает неактивированный или активный абонемент (`revokeManually`).
    pub async fn revoke_manually(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
    ) -> Result<RevokedMembership, AppError> {
        match self {
            Self::Inactive(it) => it.revoke(actor, tx).await,
            Self::Active(it) => it.revoke(actor, tx).await,
            Self::Closed(_) | Self::Revoked(_) => Err(final_error(actor)),
        }
    }

    /// Замораживает активный абонемент на [start]..[end] по причине [reason] (`freezeManually`); закончившаяся
    /// заморозка сначала снимается.
    pub async fn freeze_manually(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        start: Date,
        end: Date,
        reason: &str,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        self.active_for_transition(actor)?
            .clear_expired_freeze(actor, tx, today)
            .await?
            .freeze(actor, tx, start, end, reason, today)
            .await
    }

    /// Продлевает активный абонемент до [end] по причине [reason] (`extendManually`); закончившаяся заморозка
    /// сначала снимается.
    pub async fn extend_manually(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        end: Date,
        reason: &str,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        self.active_for_transition(actor)?
            .extend(actor, tx, end, reason, today, None)
            .await
    }

    /// Снимает заморозку сегодняшней датой (`unfreezeManually`): запланированная отменяется, действующая
    /// снимается досрочно; закончившаяся или её отсутствие — `MEMBERSHIP_NOT_FROZEN`.
    pub async fn unfreeze_manually(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        let active = self.active_for_transition(actor)?;
        let status = athletica_core::ensure_some!(
            active.freeze.as_ref().and_then(|it| it.status_at(today)),
            error(actor, "MEMBERSHIP_NOT_FROZEN", MEMBERSHIP_NOT_FROZEN)
        );
        let reason = if status == FreezeStatus::Scheduled {
            UnfreezeReason::Cancelled
        } else {
            UnfreezeReason::Manual
        };
        active.unfreeze(actor, tx, today, today, reason).await
    }

    /// Применяет положенный на дату [today] календарный переход (`advanceCalendar`): «с даты» активируется этой
    /// датой, «при первом посещении» — крайней датой, у активного снимается закончившаяся заморозка.
    pub async fn advance_calendar(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        today: Date,
    ) -> Result<Membership, AppError> {
        match self {
            Self::Inactive(it) => match it.terms.activation {
                Activation::OnDate(date) if date <= today => Ok(Self::Active(
                    it.activate(actor, tx, date, ActivationReason::OnDate)
                        .await?,
                )),
                Activation::OnFirstVisit(Some(deadline)) if deadline <= today => Ok(Self::Active(
                    it.activate(actor, tx, deadline, ActivationReason::OnDeadline)
                        .await?,
                )),
                _ => Ok(Self::Inactive(it)),
            },
            Self::Active(it) => Ok(Self::Active(
                it.clear_expired_freeze(actor, tx, today).await?,
            )),
            Self::Closed(_) | Self::Revoked(_) => Ok(self),
        }
    }

    /// Активный абонемент для перехода: неактивированный — `MEMBERSHIP_NOT_ACTIVE`, финальный —
    /// `MEMBERSHIP_FINAL`.
    fn active_for_transition(self, actor: Actor<'_>) -> Result<ActiveMembership, AppError> {
        match self {
            Self::Active(it) => Ok(it),
            Self::Inactive(_) => Err(error(actor, "MEMBERSHIP_NOT_ACTIVE", MEMBERSHIP_NOT_ACTIVE)),
            Self::Closed(_) | Self::Revoked(_) => Err(final_error(actor)),
        }
    }
}

impl InactiveMembership {
    /// Активирует абонемент с датой начала [start_date] по причине [reason]; окончание — из срока.
    pub async fn activate(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        start_date: Date,
        reason: ActivationReason,
    ) -> Result<ActiveMembership, AppError> {
        let end_date = self.terms.duration.end_date_from(start_date);
        let updated = sqlx::query(
            "UPDATE memberships SET state = 'ACTIVE', start_date = $1, end_date = $2
             WHERE id = $3 AND org_id = $4 AND state = 'INACTIVE'",
        )
        .bind(start_date.to_sqlx())
        .bind(end_date.to_sqlx())
        .bind(self.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        record_activation(actor, tx, self.terms.id, reason, start_date, end_date).await?;
        Ok(ActiveMembership {
            terms: self.terms,
            start_date,
            end_date,
            close_notified_at: None,
            freeze: None,
        })
    }

    /// Отзывает абонемент.
    pub async fn revoke(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
    ) -> Result<RevokedMembership, AppError> {
        revoke(actor, tx, self.terms, "INACTIVE", None, None).await
    }
}

impl ActiveMembership {
    /// Свойства на дату [date] (`statusAt`).
    pub fn status_at(&self, date: Date) -> ActiveStatus {
        ActiveStatus::of(
            self.start_date,
            self.end_date,
            self.terms.sessions_remaining,
            date,
        )
    }

    /// Запланированная или действующая на [today] заморозка; закончившаяся — `None` (`freezeAt`).
    pub fn freeze_at(&self, today: Date) -> Option<&MembershipFreeze> {
        self.freeze
            .as_ref()
            .filter(|it| it.status_at(today).is_some())
    }

    /// Закрывает абонемент датой [closed_on] по причине [reason]; заморозка снимается.
    pub async fn close(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        reason: CloseReason,
        closed_on: Date,
    ) -> Result<ClosedMembership, AppError> {
        self.close_with_step(actor, tx, reason, closed_on, None)
            .await
    }

    async fn close_with_step(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        reason: CloseReason,
        closed_on: Date,
        step_id: Option<BusinessProcessStepId>,
    ) -> Result<ClosedMembership, AppError> {
        let updated = sqlx::query(&format!(
            "UPDATE memberships SET state = 'CLOSED', closed_on = $1, close_reason = $2, {CLEAR_FREEZE}
             WHERE id = $3 AND org_id = $4 AND state = 'ACTIVE'"
        ))
        .bind(closed_on.to_sqlx())
        .bind(db_code(reason))
        .bind(self.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        let payload = json!({"reason": reason, "closedOn": closed_on.to_string()});
        record_event_with_step(actor, tx, self.terms.id, "CLOSED", &payload, step_id).await?;
        if let Some(step_id) = step_id {
            audit_transition(actor, tx, self.terms.id, "CLOSED", payload, Some(step_id)).await?;
        }
        Ok(self.closed(reason, closed_on))
    }

    /// Предметное состояние после закрытия, включая снятие заморозки.
    fn closed(self, close_reason: CloseReason, closed_on: Date) -> ClosedMembership {
        ClosedMembership {
            terms: self.terms,
            start_date: self.start_date,
            end_date: self.end_date,
            closed_on,
            close_reason,
        }
    }

    /// Отзывает абонемент; с действующими списаниями — `MEMBERSHIP_HAS_DEBITS`.
    pub async fn revoke(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
    ) -> Result<RevokedMembership, AppError> {
        let has_debits: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM membership_debits WHERE membership_id = $1 AND reversed_at IS NULL LIMIT 1",
        )
        .bind(self.terms.id)
        .fetch_optional(&mut *tx)
        .await?;
        athletica_core::ensure!(
            has_debits.is_none(),
            error(actor, "MEMBERSHIP_HAS_DEBITS", MEMBERSHIP_HAS_DEBITS)
        );
        revoke(
            actor,
            tx,
            self.terms,
            "ACTIVE",
            Some(self.start_date),
            Some(self.end_date),
        )
        .await
    }

    /// Замораживает абонемент на [start]..[end] по причине [reason] при сегодняшней дате [today] и сдвигает
    /// окончание на длину периода; сохранённая заморозка (даже закончившаяся) — `MEMBERSHIP_ALREADY_FROZEN`.
    /// Пишет историю и аудит.
    pub async fn freeze(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        start: Date,
        end: Date,
        reason: &str,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        if let Some(error) = freeze_period_error(actor, start, end, reason, self.end_date, today) {
            return Err(error);
        }
        athletica_core::ensure!(
            self.freeze.is_none(),
            error(
                actor,
                "MEMBERSHIP_ALREADY_FROZEN",
                MEMBERSHIP_ALREADY_FROZEN
            )
        );
        let frozen = MembershipFreeze {
            start,
            end,
            reason: kotlin_trim(reason).to_owned(),
            frozen_by: actor.employee_id(),
        };
        let new_end = self
            .end_date
            .saturating_add(i64::from(frozen.days()).days());
        let updated = sqlx::query(
            "UPDATE memberships
             SET end_date = $1, freeze_start = $2, freeze_end = $3, freeze_reason = $4, freeze_by = $5,
                 expiration_reported_at = CASE WHEN $8 THEN NULL ELSE expiration_reported_at END
             WHERE id = $6 AND org_id = $7 AND state = 'ACTIVE' AND freeze_start IS NULL",
        )
        .bind(new_end.to_sqlx())
        .bind(start.to_sqlx())
        .bind(end.to_sqlx())
        .bind(&frozen.reason)
        .bind(frozen.frozen_by)
        .bind(self.terms.id)
        .bind(actor.org_id())
        .bind(new_end >= today)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        record_event(
            actor,
            tx,
            self.terms.id,
            "FROZEN",
            json!({
                "startDate": start.to_string(),
                "endDate": end.to_string(),
                "reason": frozen.reason,
                "membershipEndDate": new_end.to_string(),
            }),
        )
        .await?;
        audit_freeze(actor, tx, self.terms.id, &frozen, None, new_end).await?;
        Ok(Self {
            end_date: new_end,
            freeze: Some(frozen),
            ..self
        })
    }

    /// Снимает заморозку в день [day] по основанию [reason] и уменьшает окончание на неиспользованные дни.
    /// Для отметки истечения использует текущую дату организации [today]. Пишет историю и аудит.
    pub async fn unfreeze(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        day: Date,
        today: Date,
        reason: UnfreezeReason,
    ) -> Result<ActiveMembership, AppError> {
        let current = athletica_core::ensure_some!(
            self.freeze.clone(),
            error(actor, "MEMBERSHIP_NOT_FROZEN", MEMBERSHIP_NOT_FROZEN)
        );
        let new_end = self
            .end_date
            .saturating_sub(i64::from(current.unused_days_from(day)).days());
        let updated = sqlx::query(&format!(
            "UPDATE memberships SET end_date = $1, {CLEAR_FREEZE},
                 expiration_reported_at = CASE WHEN $4 THEN NULL ELSE expiration_reported_at END
             WHERE id = $2 AND org_id = $3 AND state = 'ACTIVE' AND freeze_start IS NOT NULL"
        ))
        .bind(new_end.to_sqlx())
        .bind(self.terms.id)
        .bind(actor.org_id())
        .bind(new_end >= today)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        record_event(
            actor,
            tx,
            self.terms.id,
            "UNFROZEN",
            json!({
                "reason": reason,
                "startDate": current.start.to_string(),
                "endDate": current.end.to_string(),
                "membershipEndDate": new_end.to_string(),
            }),
        )
        .await?;
        audit_freeze(actor, tx, self.terms.id, &current, Some(reason), new_end).await?;
        Ok(Self {
            end_date: new_end,
            freeze: None,
            ..self
        })
    }

    /// Продлевает абонемент до [new_end] по причине [reason] (без пробелов по краям): причина обязательна, дата
    /// позже текущей, без действующей или запланированной заморозки. Закончившаяся заморозка снимается.
    /// Если на [today] абонемент перестаёт быть «к закрытию», эпизод
    /// уведомления закрывается. Пишет историю и аудит.
    async fn extend(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        new_end: Date,
        reason: &str,
        today: Date,
        step_id: Option<BusinessProcessStepId>,
    ) -> Result<ActiveMembership, AppError> {
        let trimmed = self.validate_extension(actor, new_end, reason, today)?;
        let active = self.clear_expired_freeze(actor, tx, today).await?;
        let previous_end = active.end_date;
        let extended = active.extended_to(new_end, today);
        let updated = sqlx::query(
            "UPDATE memberships SET end_date = $1, close_notified_at = $2,
                 expiration_reported_at = CASE WHEN $5 THEN NULL ELSE expiration_reported_at END
             WHERE id = $3 AND org_id = $4 AND state = 'ACTIVE' AND freeze_start IS NULL",
        )
        .bind(new_end.to_sqlx())
        .bind(extended.close_notified_at.map(ToSqlx::to_sqlx))
        .bind(extended.terms.id)
        .bind(actor.org_id())
        .bind(new_end >= today)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        let id = extended.terms.id;
        let data = json!({
            "previousEndDate": previous_end.to_string(),
            "endDate": new_end.to_string(),
            "reason": trimmed,
        });
        record_event_with_step(actor, tx, id, "EXTENDED", &data, step_id).await?;
        audit_transition(actor, tx, id, "EXTENDED", data, step_id).await?;
        Ok(extended)
    }

    /// Проверяет возможность продления и нормализует его причину.
    fn validate_extension<'a>(
        &self,
        actor: Actor<'_>,
        new_end: Date,
        reason: &'a str,
        today: Date,
    ) -> Result<&'a str, AppError> {
        let trimmed = kotlin_trim(reason);
        athletica_core::ensure!(
            !trimmed.is_empty(),
            error(
                actor,
                "EXTENSION_REASON_REQUIRED",
                MEMBERSHIP_EXTENSION_REASON_REQUIRED
            )
        );
        athletica_core::ensure!(
            new_end > self.end_date,
            error(actor, "EXTENSION_NOT_LATER", MEMBERSHIP_EXTENSION_NOT_LATER)
        );
        athletica_core::ensure!(
            self.freeze_at(today).is_none(),
            error(actor, "MEMBERSHIP_FROZEN", MEMBERSHIP_EXTENSION_FROZEN)
        );
        Ok(trimmed)
    }

    /// Вычисляет состояние после проверенного продления и снятия закончившейся заморозки.
    fn extended_to(self, new_end: Date, today: Date) -> Self {
        let mut extended = Self {
            end_date: new_end,
            freeze: None,
            ..self
        };
        if !extended.status_at(today).close_pending {
            extended.close_notified_at = None;
        }
        extended
    }

    /// Публикует первое истечение активного абонемента на дату организации [today] и ставит отметку [now].
    /// Строка абонемента остаётся заблокированной до завершения транзакции [tx].
    pub async fn report_expiration_if_due(
        &self,
        actor: Actor<'_>,
        tx: &mut Transaction<'_, Postgres>,
        today: Date,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let id = self.terms.id;
        let due: Option<bool> = sqlx::query_scalar(
            "SELECT TRUE FROM memberships
             WHERE id = $1 AND org_id = $2 AND state = 'ACTIVE' AND end_date < $3
               AND expiration_reported_at IS NULL
             FOR UPDATE",
        )
        .bind(id)
        .bind(actor.org_id())
        .bind(today.to_sqlx())
        .fetch_optional(&mut **tx)
        .await?;
        if due.is_some() {
            events::publish(
                actor,
                tx,
                &DomainEvent::MembershipExpired { membership_id: id },
                now,
            )
            .await?;
            let updated = sqlx::query(
                "UPDATE memberships SET expiration_reported_at = $1 WHERE id = $2 AND org_id = $3",
            )
            .bind(now.to_sqlx())
            .bind(id)
            .bind(actor.org_id())
            .execute(&mut **tx)
            .await?
            .rows_affected();
            require_transition(actor, updated)?;
        }
        Ok(())
    }

    /// Положено ли выдавшему первое уведомление об исчерпании занятий до истечения срока на дату [date].
    pub fn close_notification_due_at(&self, date: Date) -> bool {
        self.close_notified_at.is_none()
            && self.terms.close_mode == CloseMode::Manual
            && self.terms.sessions_remaining == Some(0)
            && self.end_date >= date
    }

    /// Отмечает уведомление «к закрытию» отправленным в момент [now] и пишет историю с получателем — выдавшим
    /// (`markCloseNotified`); уже отмеченное в эпизоде — `MEMBERSHIP_CHANGED_CONCURRENTLY`.
    pub async fn mark_close_notified(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<ActiveMembership, AppError> {
        let updated = sqlx::query(
            "UPDATE memberships SET close_notified_at = $1
             WHERE id = $2 AND org_id = $3 AND state = 'ACTIVE' AND close_notified_at IS NULL",
        )
        .bind(now.to_sqlx())
        .bind(self.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        require_transition(actor, updated)?;
        let mut payload = Map::new();
        if let Some(recipient) = self.terms.issued_by {
            payload.insert("recipientId".into(), json!(recipient));
        }
        record_event(
            actor,
            tx,
            self.terms.id,
            "CLOSE_NOTIFIED",
            Value::Object(payload),
        )
        .await?;
        Ok(Self {
            close_notified_at: Some(now),
            ..self
        })
    }

    /// Снимает закончившуюся к [today] заморозку с основанием «истекла» (`clearExpiredFreeze`).
    async fn clear_expired_freeze(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        match &self.freeze {
            Some(freeze) if today > freeze.end => {
                self.unfreeze(actor, tx, today, today, UnfreezeReason::Expired)
                    .await
            }
            _ => Ok(self),
        }
    }
}

/// Абонемент [id] организации с блокировкой строки до конца транзакции (`byId`, `FOR UPDATE OF m`); нет —
/// `MEMBERSHIP_NOT_FOUND`.
pub async fn by_id(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
) -> Result<Membership, AppError> {
    load_by_id(actor, tx, id, " FOR UPDATE OF m").await
}

/// Снимок абонемента [id] организации для чтения без блокировки строки.
pub(crate) async fn snapshot_by_id(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    id: MembershipId,
) -> Result<Membership, AppError> {
    load_by_id(actor, conn, id, "").await
}

/// Читает абонемент с блокировкой, заданной статическим SQL-фрагментом [lock].
async fn load_by_id(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    id: MembershipId,
    lock: &'static str,
) -> Result<Membership, AppError> {
    let row: Option<MembershipRow> = sqlx::query_as(&format!(
        "{SELECT_MEMBERSHIP} WHERE m.id = $1 AND m.org_id = $2{lock}"
    ))
    .bind(id)
    .bind(actor.org_id())
    .fetch_optional(conn)
    .await?;
    let row = athletica_core::ensure_some!(
        row,
        error(actor, "MEMBERSHIP_NOT_FOUND", MEMBERSHIP_NOT_FOUND)
    );
    row.into_membership(actor)
}

/// Абонементы клиента [client_id] организации, новые сверху (`forClient`).
pub async fn for_client(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<Vec<Membership>, AppError> {
    let rows: Vec<MembershipRow> = sqlx::query_as(&format!(
        "{SELECT_MEMBERSHIP} WHERE m.client_id = $1 AND m.org_id = $2 ORDER BY m.created_at DESC, m.id DESC"
    ))
    .bind(client_id)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|row| row.into_membership(Actor::Employee(ctx)))
        .collect()
}

/// Подбирает абонемент клиента [client_id] для списания занятия группы [group_id] от [session_date] при
/// сегодняшней дате [today] и блокирует его строку (`debitCandidate`). Кандидат перепроверяется после блокировки
/// ([`Membership::is_debit_candidate`]); перехваченный параллельной транзакцией подбирается заново, до трёх раз.
/// `None` — подходящих нет; все попытки перехвачены — внутренняя ошибка (временный сбой, сверку повторяет воркер,
/// `MembershipDebitConflict`).
pub async fn debit_candidate(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    client_id: ClientId,
    group_id: GroupId,
    session_date: Date,
    today: Date,
) -> Result<Option<Membership>, AppError> {
    let sql = format!(
        "{SELECT_MEMBERSHIP} WHERE {} ORDER BY {} LIMIT 1 FOR UPDATE OF m",
        candidate_condition("$1", "$2", "$3", "$4", "$5"),
        candidate_order("$4", "$5"),
    );
    for _ in 0..CANDIDATE_ATTEMPTS {
        let row: Option<MembershipRow> = sqlx::query_as(&sql)
            .bind(actor.org_id())
            .bind(client_id)
            .bind(group_id)
            .bind(session_date.to_sqlx())
            .bind(today.to_sqlx())
            .fetch_optional(&mut *tx)
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let candidate = row.into_membership(actor)?;
        if candidate.is_debit_candidate(group_id, session_date, today) {
            return Ok(Some(candidate));
        }
    }
    Err(debit_conflict(format!(
        "Абонемент клиента {client_id} для занятия от {session_date} перехвачен параллельными списаниями"
    )))
}

/// Выдаёт абонемент [params] и оформляет его продажу [sale_id] книгой [ledger] одной транзакцией
/// (`issueMembership`): позиция продажи вида «абонемент» на цену, затем абонемент со ссылкой на неё.
pub async fn issue(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    params: IssueParams,
    sale_id: SaleId,
) -> Result<Membership, AppError> {
    let line = SaleLine {
        name: params.name.clone(),
        quantity: 1,
        unit_price: params.price,
    };
    let items = sales::create(
        ctx,
        tx,
        ledger,
        sale_id,
        params.client_id,
        params.issued_on,
        &[line],
        SaleItemKind::Membership,
    )
    .await?;
    let item = items
        .first()
        .copied()
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("Продажа абонемента без позиции")))?;
    issue_for_item(ctx, tx, params, item).await
}

/// Сохраняет абонемент [params] на позицию продажи [item] с записью истории о выдаче (и активации, если
/// абонемент активируется при выдаче) и аудитом (`DbMemberships.issue`, `AuditMemberships.issue`).
async fn issue_for_item(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    params: IssueParams,
    item: SaleItemId,
) -> Result<Membership, AppError> {
    let actor = Actor::Employee(ctx);
    let item_found: Option<SaleItemId> = sqlx::query_scalar(
        "SELECT i.id FROM sale_items i JOIN sales s ON s.id = i.sale_id
         WHERE i.id = $1 AND s.org_id = $2 AND s.client_id = $3 AND i.kind = 'membership'
           AND s.cancelled_at IS NULL",
    )
    .bind(item)
    .bind(ctx.org_id)
    .bind(params.client_id)
    .fetch_optional(&mut *tx)
    .await?;
    athletica_core::ensure!(
        item_found.is_some(),
        error(actor, "SALE_ITEM_NOT_FOUND", MEMBERSHIP_SALE_ITEM_NOT_FOUND)
    );
    if let Some(tariff_id) = params.tariff_plan_id {
        let found: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM subscription_tariffs WHERE id = $1 AND org_id = $2")
                .bind(tariff_id)
                .bind(ctx.org_id)
                .fetch_optional(&mut *tx)
                .await?;
        athletica_core::ensure!(
            found.is_some(),
            error(actor, "TARIFF_NOT_FOUND", MEMBERSHIP_TARIFF_NOT_FOUND)
        );
    }
    let sessions = params.sessions.map(PositiveInt::get);
    let start_date = issue_outcome(
        actor,
        params.activation,
        params.close_mode,
        sessions,
        &params.group_ids,
        params.issued_on,
    )?;
    let end_date = start_date.map(|it| params.duration.end_date_from(it));
    let state = if start_date.is_some() {
        "ACTIVE"
    } else {
        "INACTIVE"
    };
    let id = params.id;
    sqlx::query(
        "INSERT INTO memberships
             (id, org_id, client_id, tariff_plan_id, name, sessions_total, sessions_remaining,
              start_date, end_date, sale_item_id, issued_by, state, activation_mode, activate_on,
              activation_deadline, duration_value, duration_unit, close_mode, issued_on)
         VALUES ($1, $2, $3, $4, $5, $6, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(params.client_id)
    .bind(params.tariff_plan_id)
    .bind(&params.name)
    .bind(sessions)
    .bind(start_date.map(ToSqlx::to_sqlx))
    .bind(end_date.map(ToSqlx::to_sqlx))
    .bind(item)
    .bind(ctx.employee.id)
    .bind(state)
    .bind(db_code(params.activation.mode()))
    .bind(params.activation.activate_on().map(ToSqlx::to_sqlx))
    .bind(params.activation.deadline().map(ToSqlx::to_sqlx))
    .bind(params.duration.value)
    .bind(params.duration.unit.code())
    .bind(db_code(params.close_mode))
    .bind(params.issued_on.to_sqlx())
    .execute(&mut *tx)
    .await?;
    let mut distinct = params.group_ids.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let linked = sqlx::query(
        "INSERT INTO membership_groups (membership_id, group_id)
         SELECT $1, g.id FROM groups g WHERE g.id = ANY($2) AND g.org_id = $3",
    )
    .bind(id)
    .bind(&distinct)
    .bind(ctx.org_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    athletica_core::ensure!(
        usize::try_from(linked).is_ok_and(|it| it == distinct.len()),
        error(actor, "GROUP_NOT_FOUND", MEMBERSHIP_GROUP_NOT_FOUND)
    );
    let mut payload = Map::new();
    payload.insert("activationMode".into(), json!(params.activation.mode()));
    payload.insert("closeMode".into(), json!(params.close_mode));
    if let Some(date) = params.activation.activate_on() {
        payload.insert("activateOn".into(), json!(date.to_string()));
    }
    if let Some(date) = params.activation.deadline() {
        payload.insert("activationDeadline".into(), json!(date.to_string()));
    }
    record_event(actor, tx, id, "ISSUED", Value::Object(payload)).await?;
    if let (Some(start), Some(end)) = (start_date, end_date) {
        record_activation(actor, tx, id, ActivationReason::OnIssue, start, end).await?;
    }
    let membership = by_id(actor, tx, id).await?;
    let data = json!({
        "clientId": params.client_id,
        "tariffPlanId": params.tariff_plan_id,
        "name": params.name,
        "sessionsTotal": sessions,
        "groupIds": params.group_ids,
        "activationMode": params.activation.mode(),
        "closeMode": params.close_mode,
        "issuedOn": params.issued_on.to_string(),
        "price": membership.terms().price,
    });
    audit::log(ctx, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await?;
    Ok(membership)
}

/// Строка [`SELECT_MEMBERSHIP`].
#[derive(sqlx::FromRow)]
struct MembershipRow {
    /// Идентификатор.
    id: MembershipId,
    /// Клиент.
    client_id: ClientId,
    /// Тариф.
    tariff_plan_id: Option<TariffPlanId>,
    /// Название.
    name: String,
    /// Всего занятий.
    sessions_total: Option<i32>,
    /// Остаток.
    sessions_remaining: Option<i32>,
    /// Дата начала.
    start_date: Option<jiff_sqlx::Date>,
    /// Дата окончания.
    end_date: Option<jiff_sqlx::Date>,
    /// Цена позиции продажи.
    price: Decimal,
    /// Выдавший сотрудник.
    issued_by: Option<EmployeeId>,
    /// Состояние.
    state: String,
    /// Режим активации.
    activation_mode: String,
    /// Дата активации.
    activate_on: Option<jiff_sqlx::Date>,
    /// Крайняя дата активации.
    activation_deadline: Option<jiff_sqlx::Date>,
    /// Значение срока.
    duration_value: i32,
    /// Единица срока.
    duration_unit: String,
    /// Режим закрытия.
    close_mode: String,
    /// Дата выдачи.
    issued_on: jiff_sqlx::Date,
    /// Момент уведомления «к закрытию».
    close_notified_at: Option<jiff_sqlx::Timestamp>,
    /// Дата закрытия.
    closed_on: Option<jiff_sqlx::Date>,
    /// Причина закрытия.
    close_reason: Option<String>,
    /// Начало заморозки.
    freeze_start: Option<jiff_sqlx::Date>,
    /// Конец заморозки.
    freeze_end: Option<jiff_sqlx::Date>,
    /// Причина заморозки.
    freeze_reason: Option<String>,
    /// Оформивший заморозку.
    freeze_by: Option<EmployeeId>,
    /// Группы `[{id, name}]`.
    groups: Json<Vec<MembershipGroup>>,
}

impl MembershipRow {
    /// Абонемент нужного состояния; валюта цены — организации [actor].
    fn into_membership(self, actor: Actor<'_>) -> Result<Membership, AppError> {
        let date = |it: Option<jiff_sqlx::Date>, column: &str| {
            it.map(|it| it.to_jiff()).ok_or_else(|| {
                AppError::Internal(anyhow::anyhow!("Абонемент {} без {column}", self.id))
            })
        };
        let activation = match from_db_code::<ActivationMode>(&self.activation_mode)? {
            ActivationMode::Immediate => Activation::Immediate,
            ActivationMode::OnDate => Activation::OnDate(date(self.activate_on, "activate_on")?),
            ActivationMode::OnFirstVisit => {
                Activation::OnFirstVisit(self.activation_deadline.map(|it| it.to_jiff()))
            }
        };
        let start_date = self.start_date.map(|it| it.to_jiff());
        let end_date = self.end_date.map(|it| it.to_jiff());
        let freeze = match self.freeze_start {
            Some(start) => Some(MembershipFreeze {
                start: start.to_jiff(),
                end: date(self.freeze_end, "freeze_end")?,
                reason: self.freeze_reason.clone().unwrap_or_default(),
                frozen_by: self.freeze_by,
            }),
            None => None,
        };
        let start = date(self.start_date, "start_date");
        let end = date(self.end_date, "end_date");
        let closed_on = date(self.closed_on, "closed_on");
        let close_notified_at = self.close_notified_at.map(|it| it.to_jiff());
        let state = self.state.clone();
        let close_reason = self.close_reason.clone();
        let terms = Terms {
            id: self.id,
            client_id: self.client_id,
            tariff_plan_id: self.tariff_plan_id,
            name: self.name,
            sessions_total: self.sessions_total,
            duration: MembershipDuration {
                value: self.duration_value,
                unit: DurationUnit::from_code(&self.duration_unit)?,
            },
            groups: self.groups.0,
            price: Money::from_db(self.price, actor.currency())?,
            close_mode: from_db_code(&self.close_mode)?,
            issued_on: self.issued_on.to_jiff(),
            issued_by: self.issued_by,
            activation,
            sessions_remaining: self.sessions_remaining,
        };
        Ok(match state.as_str() {
            "INACTIVE" if activation != Activation::Immediate => {
                Membership::Inactive(InactiveMembership { terms })
            }
            "ACTIVE" => Membership::Active(ActiveMembership {
                terms,
                start_date: start?,
                end_date: end?,
                close_notified_at,
                freeze,
            }),
            "CLOSED" => Membership::Closed(ClosedMembership {
                terms,
                start_date: start?,
                end_date: end?,
                closed_on: closed_on?,
                close_reason: from_db_code(close_reason.as_deref().unwrap_or_default())?,
            }),
            "REVOKED" => Membership::Revoked(RevokedMembership {
                terms,
                start_date,
                end_date,
            }),
            other => {
                return Err(AppError::Internal(anyhow::anyhow!(
                    "Абонемент {} в недопустимом состоянии {other}",
                    terms.id
                )));
            }
        })
    }
}

/// Отзывает абонемент [terms] из состояния [from]; даты — если были.
async fn revoke(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    terms: Terms,
    from: &str,
    start_date: Option<Date>,
    end_date: Option<Date>,
) -> Result<RevokedMembership, AppError> {
    let updated = sqlx::query(&format!(
        "UPDATE memberships SET state = 'REVOKED', {CLEAR_FREEZE} WHERE id = $1 AND org_id = $2 AND state = $3"
    ))
    .bind(terms.id)
    .bind(actor.org_id())
    .bind(from)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    require_transition(actor, updated)?;
    record_event(actor, tx, terms.id, "REVOKED", json!({})).await?;
    Ok(RevokedMembership {
        terms,
        start_date,
        end_date,
    })
}

/// Пишет в историю активацию абонемента [id] по причине [reason] со сроком [start]..[end].
async fn record_activation(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
    reason: ActivationReason,
    start: Date,
    end: Date,
) -> Result<(), AppError> {
    record_event(
        actor,
        tx,
        id,
        "ACTIVATED",
        json!({"reason": reason, "startDate": start.to_string(), "endDate": end.to_string()}),
    )
    .await
}

/// Пишет запись истории вида [kind] с данными [payload] абонемента [id] (`recordMembershipEvent`); автор —
/// сотрудник [actor], у системы — `NULL`.
async fn record_event(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
    kind: &str,
    payload: Value,
) -> Result<(), AppError> {
    record_event_with_step(actor, tx, id, kind, &payload, None).await
}

async fn record_event_with_step(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
    kind: &str,
    payload: &Value,
    step_id: Option<BusinessProcessStepId>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO membership_events (org_id, membership_id, actor_id, kind, payload, business_process_step_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(actor.org_id())
    .bind(id)
    .bind(actor.employee_id())
    .bind(kind)
    .bind(Json(payload))
    .bind(step_id)
    .execute(tx)
    .await?;
    Ok(())
}

async fn audit_transition(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
    action: &str,
    mut data: Value,
    step_id: Option<BusinessProcessStepId>,
) -> Result<(), AppError> {
    data["action"] = json!(action);
    if let Some(step_id) = step_id {
        let run_id: BusinessProcessRunId = sqlx::query_scalar(
            "SELECT run_id FROM business_process_steps WHERE org_id = $1 AND id = $2",
        )
        .bind(actor.org_id())
        .bind(step_id)
        .fetch_one(&mut *tx)
        .await?;
        data["businessProcessRunId"] = json!(run_id);
        data["businessProcessStepId"] = json!(step_id);
    }
    audit::log_by(actor, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await
}

/// Пишет в аудит оформление ([unfreeze_reason] `None`) или снятие заморозки [freeze] с новой датой окончания
/// [membership_end] — снимок `FreezeAuditData`.
async fn audit_freeze(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: MembershipId,
    freeze: &MembershipFreeze,
    unfreeze_reason: Option<UnfreezeReason>,
    membership_end: Date,
) -> Result<(), AppError> {
    let data = json!({
        "action": if unfreeze_reason.is_none() { "FROZEN" } else { "UNFROZEN" },
        "unfreezeReason": unfreeze_reason,
        "freezeStart": freeze.start.to_string(),
        "freezeEnd": freeze.end.to_string(),
        "freezeReason": freeze.reason,
        "membershipEndDate": membership_end.to_string(),
    });
    audit::log_by(actor, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await
}

/// Отклоняет переход, если строка не обновлена: состояние изменилось параллельно (`requireTransition`).
fn require_transition(actor: Actor<'_>, updated: u64) -> Result<(), AppError> {
    athletica_core::ensure!(
        updated == 1,
        error(
            actor,
            "MEMBERSHIP_CHANGED_CONCURRENTLY",
            MEMBERSHIP_CHANGED_CONCURRENTLY
        )
    );
    Ok(())
}

/// `MEMBERSHIP_FINAL` — абонемент закрыт или отозван.
fn final_error(actor: Actor<'_>) -> AppError {
    error(actor, "MEMBERSHIP_FINAL", MEMBERSHIP_FINAL)
}

/// Временный сбой из-за параллельных списаний (`MembershipDebitConflict`): не бизнес-ошибка, транзакция
/// откатывается, сверку повторяет воркер событий.
fn debit_conflict(message: String) -> AppError {
    AppError::Internal(anyhow::anyhow!(message))
}
