//! Списания занятий с абонементов — аналог `AttendanceDebit.kt`, `DbMembership.debit/recordDebt/reverse` и
//! `DbMemberships.repayDebt/activeDebit`.
//!
//! Решение о списании принимается по текущему состоянию журнала, а не по событию: «должно быть списание» —
//! занятие проведено и отметка «пришёл» ([`Participation::should_be_debited`]). Сверку по событиям посещаемости
//! вызывает обработчик событий (`DebitReconciliation`, `server::workers::memberships`); погашение долга — сотрудник.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::{ActivationReason, CloseMode, CloseReason, UnfreezeReason};
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientId, MembershipId, SessionId};
use i18n::memberships::{
    DEBT_SESSIONS_REQUIRED, MEMBERSHIP_DEBT_EXCEEDS_REMAINING, MEMBERSHIP_NOT_ACTIVE,
    MEMBERSHIP_NOT_FOUND, SESSION_ALREADY_DEBITED, SESSION_NOT_UNPAID,
};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::rules::error;
use super::{
    Activation, ActiveMembership, ClosedMembership, Membership, by_id, debit_candidate,
    debit_conflict, record_event, require_transition,
};
use crate::attendance::{Participation, lock_participation};

/// Вид списания — значение `membership_debits.kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebitKind {
    /// Списание при проведении занятия или правке отметки.
    Regular,
    /// Погашение долга сотрудником.
    Debt,
}

impl DebitKind {
    /// Значение колонки.
    fn code(self) -> &'static str {
        match self {
            Self::Regular => "REGULAR",
            Self::Debt => "DEBT",
        }
    }
}

/// Действующее списание занятия клиента с абонемента (`MembershipDebit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipDebit {
    /// Идентификатор списания.
    pub id: Uuid,
    /// Абонемент.
    pub membership_id: MembershipId,
    /// Клиент-участник.
    pub client_id: ClientId,
    /// Занятие.
    pub session_id: SessionId,
    /// Дата занятия.
    pub session_date: Date,
    /// Вид списания.
    pub kind: DebitKind,
}

/// Итог сверки, давшей списание: абонемент после него и признак активации этим списанием (`AppliedDebit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedDebit {
    /// Абонемент после списания.
    pub membership: Membership,
    /// Абонемент активирован этим списанием.
    pub activated: bool,
}

impl Membership {
    /// Совпадает ли участие [participation] с абонементом: должно списываться, тот же клиент, группа абонемента.
    fn matches(&self, participation: &Participation) -> bool {
        let terms = self.terms();
        participation.should_be_debited()
            && participation.client_id == terms.client_id
            && participation
                .group_id
                .is_some_and(|group| terms.groups.iter().any(|it| it.id == group))
    }

    /// Списывает занятие [participation] с подобранного абонемента (`applyAttendanceDebit`): неактивированный
    /// активируется («с даты» — этой датой, «при первом посещении» — датой занятия), посещение в период
    /// заморозки её снимает.
    async fn apply_attendance_debit(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        participation: &Participation,
        today: Date,
    ) -> Result<Membership, AppError> {
        let day = participation.session_date;
        let suitable = participation.group_id.is_some_and(|group| {
            self.matches(participation) && self.is_debit_candidate(group, day, today)
        });
        athletica_core::ensure!(suitable, not_unpaid(actor));
        let active = match self {
            Self::Active(active) => {
                if active.freeze_at(today).is_some_and(|it| it.covers(day)) {
                    active
                        .unfreeze(actor, tx, day, today, UnfreezeReason::Visit)
                        .await?
                } else {
                    active
                }
            }
            Self::Inactive(inactive) => {
                let (start, reason) = match inactive.terms.activation.activate_on() {
                    Some(date) => (date, ActivationReason::OnDate),
                    None => (day, ActivationReason::FirstVisit),
                };
                inactive.activate(actor, tx, start, reason).await?
            }
            Self::Closed(_) | Self::Revoked(_) => {
                return Err(AppError::Internal(anyhow::anyhow!(
                    "Подобран абонемент в финальном состоянии"
                )));
            }
        };
        active.debit(actor, tx, participation, today).await
    }
}

impl ActiveMembership {
    /// Списывает одно занятие [participation] (`debit`): остаток −1 guarded-обновлением (обнулённый параллельно —
    /// временный сбой), списание и история; при режиме «при списании последнего» и остатке 0 абонемент
    /// закрывается датой [today].
    pub async fn debit(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        participation: &Participation,
        today: Date,
    ) -> Result<Membership, AppError> {
        let membership = Membership::Active(self);
        let suitable = participation.group_id.is_some_and(|group| {
            membership.matches(participation)
                && membership.is_debit_candidate(group, participation.session_date, today)
        });
        athletica_core::ensure!(suitable, not_unpaid(actor));
        let Membership::Active(this) = membership else {
            unreachable!("абонемент выше — активный");
        };
        let updated = sqlx::query(
            "UPDATE memberships SET sessions_remaining = sessions_remaining - 1
             WHERE id = $1 AND org_id = $2 AND state = 'ACTIVE'
               AND (sessions_remaining IS NULL OR sessions_remaining > 0)",
        )
        .bind(this.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if updated != 1 {
            return Err(debit_conflict(format!(
                "Абонемент {} изменён параллельно при списании занятия {}",
                this.terms.id, participation.session_id
            )));
        }
        insert_debit(actor, tx, &this, participation, DebitKind::Regular).await?;
        let remaining = this.terms.sessions_remaining.map(|it| it - 1);
        this.after_debit(actor, tx, remaining, today).await
    }

    /// Гасит неоплаченные занятия [sessions] одним списанием каждого (`recordDebt`); больше остатка —
    /// `DEBT_EXCEEDS_REMAINING`.
    async fn record_debt(
        self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        sessions: &[Participation],
        today: Date,
    ) -> Result<Membership, AppError> {
        let count = i32::try_from(sessions.len()).unwrap_or(i32::MAX);
        let exceeds = || {
            error(
                actor,
                "DEBT_EXCEEDS_REMAINING",
                MEMBERSHIP_DEBT_EXCEEDS_REMAINING,
            )
        };
        athletica_core::ensure!(
            self.terms.sessions_remaining.is_none_or(|it| count <= it),
            exceeds()
        );
        let updated = sqlx::query(
            "UPDATE memberships SET sessions_remaining = sessions_remaining - $1
             WHERE id = $2 AND org_id = $3 AND state = 'ACTIVE'
               AND (sessions_remaining IS NULL OR sessions_remaining >= $1)",
        )
        .bind(count)
        .bind(self.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(updated == 1, exceeds());
        for session in sessions {
            insert_debit(actor, tx, &self, session, DebitKind::Debt).await?;
        }
        let remaining = self.terms.sessions_remaining.map(|it| it - count);
        self.after_debit(actor, tx, remaining, today).await
    }

    /// Абонемент с остатком [remaining] после списания; «при списании последнего» с остатком 0 закрывается.
    async fn after_debit(
        mut self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        remaining: Option<i32>,
        today: Date,
    ) -> Result<Membership, AppError> {
        self.terms.sessions_remaining = remaining;
        if self.terms.close_mode == CloseMode::OnLastSession && remaining == Some(0) {
            let closed = self
                .close(actor, tx, CloseReason::LastSession, today)
                .await?;
            return Ok(Membership::Closed(closed));
        }
        Ok(Membership::Active(self))
    }

    /// Возвращает занятие списания [debit] в момент [now] (`reverse`); если на [today] абонемент больше не
    /// «к закрытию», эпизод уведомления закрывается.
    pub async fn reverse(
        mut self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        debit: &MembershipDebit,
        today: Date,
        now: Timestamp,
    ) -> Result<ActiveMembership, AppError> {
        reverse_debit(actor, tx, self.terms.id, debit, now).await?;
        self.terms.sessions_remaining = self.terms.sessions_remaining.map(|it| it + 1);
        if self.close_notified_at.is_none() || self.status_at(today).close_pending {
            return Ok(self);
        }
        sqlx::query(
            "UPDATE memberships SET close_notified_at = NULL WHERE id = $1 AND org_id = $2",
        )
        .bind(self.terms.id)
        .bind(actor.org_id())
        .execute(&mut *tx)
        .await?;
        self.close_notified_at = None;
        Ok(self)
    }
}

impl ClosedMembership {
    /// Возвращает занятие списания [debit] на закрытый абонемент в момент [now]: остаток растёт, состояние
    /// остаётся «Закрыт».
    pub async fn reverse(
        mut self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        debit: &MembershipDebit,
        now: Timestamp,
    ) -> Result<ClosedMembership, AppError> {
        reverse_debit(actor, tx, self.terms.id, debit, now).await?;
        self.terms.sessions_remaining = self.terms.sessions_remaining.map(|it| it + 1);
        Ok(self)
    }
}

/// Действующее списание за участие клиента [client_id] в занятии [session_id] (`activeDebit`).
pub async fn active_debit(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    session_id: SessionId,
    client_id: ClientId,
) -> Result<Option<MembershipDebit>, AppError> {
    let row: Option<(Uuid, MembershipId, jiff_sqlx::Date, String)> = sqlx::query_as(
        "SELECT d.id, d.membership_id, s.date, d.kind
         FROM membership_debits d
         JOIN sessions s ON s.id = d.session_id
         WHERE d.session_id = $1 AND d.client_id = $2 AND d.org_id = $3 AND d.reversed_at IS NULL",
    )
    .bind(session_id)
    .bind(client_id)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?;
    Ok(row.map(|(id, membership_id, date, kind)| MembershipDebit {
        id,
        membership_id,
        client_id,
        session_id,
        session_date: date.to_jiff(),
        kind: if kind == "DEBT" {
            DebitKind::Debt
        } else {
            DebitKind::Regular
        },
    }))
}

/// Гасит долги абонемента [id] — неоплаченные занятия [session_ids] — одной операцией (`repayDebt`). Сначала
/// блокирует участия (в порядке занятий, как сверка списаний), затем абонемент. Пустой набор —
/// `DEBT_SESSIONS_REQUIRED`; неактивный абонемент — `MEMBERSHIP_NOT_ACTIVE` (у закрытого с уже списанным с него
/// занятием — `ALREADY_DEBITED`); занятие не из неоплаченных клиента в группах абонемента — `SESSION_NOT_UNPAID`;
/// уже списанное — `ALREADY_DEBITED`.
pub async fn repay_debt(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: MembershipId,
    session_ids: &[SessionId],
    today: Date,
) -> Result<Membership, AppError> {
    let actor = Actor::Employee(ctx);
    let mut ids: Vec<SessionId> = Vec::new();
    for session_id in session_ids {
        if !ids.contains(session_id) {
            ids.push(*session_id);
        }
    }
    athletica_core::ensure!(
        !ids.is_empty(),
        error(actor, "DEBT_SESSIONS_REQUIRED", DEBT_SESSIONS_REQUIRED)
    );
    let client_id: Option<ClientId> =
        sqlx::query_scalar("SELECT client_id FROM memberships WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *tx)
            .await?;
    let client_id = athletica_core::ensure_some!(
        client_id,
        error(actor, "MEMBERSHIP_NOT_FOUND", MEMBERSHIP_NOT_FOUND)
    );
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    let mut locked = Vec::with_capacity(sorted.len());
    for session_id in sorted {
        locked.push((
            session_id,
            lock_participation(ctx.org_id, tx, session_id, client_id).await?,
        ));
    }
    let membership = by_id(actor, tx, id).await?;
    let Membership::Active(active) = membership else {
        if matches!(membership, Membership::Closed(_)) {
            for session_id in &ids {
                let debit = active_debit(actor, tx, *session_id, client_id).await?;
                athletica_core::ensure!(
                    debit.is_none_or(|it| it.membership_id != id),
                    already_debited(actor)
                );
            }
        }
        return Err(error(actor, "MEMBERSHIP_NOT_ACTIVE", MEMBERSHIP_NOT_ACTIVE));
    };
    let check = Membership::Active(active);
    let mut sessions = Vec::with_capacity(ids.len());
    for session_id in &ids {
        let participation = locked
            .iter()
            .find(|(it, _)| it == session_id)
            .and_then(|(_, it)| it.clone())
            .filter(|it| check.matches(it));
        let participation = athletica_core::ensure_some!(participation, not_unpaid(actor));
        let debit = active_debit(actor, tx, *session_id, client_id).await?;
        athletica_core::ensure!(debit.is_none(), already_debited(actor));
        sessions.push(participation);
    }
    let Membership::Active(active) = check else {
        unreachable!("абонемент выше — активный");
    };
    active.record_debt(actor, tx, &sessions, today).await
}

/// Сверяет списание за участие клиента [client_id] в занятии [session_id] с журналом в транзакции фоновой сверки
/// (`DebitReconciliation.reconcileParticipation` без уведомления «к закрытию» и задачи «Проверить клиента» — их
/// добавляет обработчик `server::workers::memberships`): блокирует участие, при «не должно» возвращает действующее списание, при
/// «должно, но нет» подбирает абонемент на сегодняшнюю дату [today] и списывает. При поздней активации первым
/// посещением публикует истечение в [tx], если абонемент после списания активен. `None` — списания не было
/// (нормальный исход: занятие остаётся неоплаченным).
pub async fn reconcile_debit(
    actor: Actor<'_>,
    tx: &mut Transaction<'_, Postgres>,
    session_id: SessionId,
    client_id: ClientId,
    today: Date,
    now: Timestamp,
) -> Result<Option<AppliedDebit>, AppError> {
    let participation = lock_participation(actor.org_id(), tx, session_id, client_id).await?;
    let existing = active_debit(actor, tx, session_id, client_id).await?;
    let participation = match participation {
        Some(it) if it.should_be_debited() => it,
        _ => {
            if let Some(debit) = existing {
                match by_id(actor, tx, debit.membership_id).await? {
                    Membership::Active(it) => {
                        it.reverse(actor, tx, &debit, today, now).await?;
                    }
                    Membership::Closed(it) => {
                        it.reverse(actor, tx, &debit, now).await?;
                    }
                    Membership::Inactive(_) | Membership::Revoked(_) => {
                        return Err(AppError::Internal(anyhow::anyhow!(
                            "Действующее списание {} на абонементе без списаний",
                            debit.id
                        )));
                    }
                }
            }
            return Ok(None);
        }
    };
    if existing.is_some() {
        return Ok(None);
    }
    let Some(group_id) = participation.group_id else {
        return Ok(None);
    };
    let candidate = debit_candidate(
        actor,
        tx,
        client_id,
        group_id,
        participation.session_date,
        today,
    )
    .await?;
    let Some(membership) = candidate else {
        return Ok(None);
    };
    let activated = matches!(membership, Membership::Inactive(_));
    let first_visit =
        activated && matches!(membership.terms().activation, Activation::OnFirstVisit(_));
    let membership = membership
        .apply_attendance_debit(actor, tx, &participation, today)
        .await?;
    if first_visit && let Membership::Active(active) = &membership {
        active
            .report_expiration_if_due(actor, tx, today, now)
            .await?;
    }
    Ok(Some(AppliedDebit {
        membership,
        activated,
    }))
}

/// Пишет списание вида [kind] за участие [participation] с абонемента [membership] и запись истории.
async fn insert_debit(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    membership: &ActiveMembership,
    participation: &Participation,
    kind: DebitKind,
) -> Result<(), AppError> {
    let inserted = sqlx::query(
        "INSERT INTO membership_debits (org_id, membership_id, client_id, session_id, kind)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(actor.org_id())
    .bind(membership.terms.id)
    .bind(membership.terms.client_id)
    .bind(participation.session_id)
    .bind(kind.code())
    .execute(&mut *tx)
    .await;
    // Как в Kotlin: гонку переводит в ALREADY_DEBITED только погашение долга, сверка откатывается как сбой.
    match kind {
        DebitKind::Debt => {
            inserted.on_violation("uq_membership_debits_active", || already_debited(actor))?
        }
        DebitKind::Regular => inserted?,
    };
    record_event(
        actor,
        tx,
        membership.terms.id,
        "DEBITED",
        debit_payload(participation.session_id, participation.session_date, kind),
    )
    .await
}

/// Отменяет списание [debit] абонемента [membership_id] в момент [now], возвращает занятие в остаток и пишет
/// историю (`reverseDebit`).
async fn reverse_debit(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    membership_id: MembershipId,
    debit: &MembershipDebit,
    now: Timestamp,
) -> Result<(), AppError> {
    let reversed = sqlx::query(
        "UPDATE membership_debits SET reversed_at = $1
         WHERE id = $2 AND membership_id = $3 AND org_id = $4 AND reversed_at IS NULL",
    )
    .bind(now.to_sqlx())
    .bind(debit.id)
    .bind(membership_id)
    .bind(actor.org_id())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    require_transition(actor, reversed)?;
    sqlx::query(
        "UPDATE memberships SET sessions_remaining = sessions_remaining + 1 WHERE id = $1 AND org_id = $2",
    )
    .bind(membership_id)
    .bind(actor.org_id())
    .execute(&mut *tx)
    .await?;
    record_event(
        actor,
        tx,
        membership_id,
        "DEBIT_REVERSED",
        json!({
            "sessionId": debit.session_id,
            "sessionDate": debit.session_date.to_string(),
        }),
    )
    .await
}

/// Данные записи истории о списании (`debitPayload`).
fn debit_payload(session_id: SessionId, session_date: Date, kind: DebitKind) -> Value {
    json!({
        "sessionId": session_id,
        "sessionDate": session_date.to_string(),
        "kind": kind.code(),
    })
}

/// `SESSION_NOT_UNPAID`.
fn not_unpaid(actor: Actor<'_>) -> AppError {
    error(actor, "SESSION_NOT_UNPAID", SESSION_NOT_UNPAID)
}

/// `ALREADY_DEBITED` (`sessionAlreadyDebited`).
fn already_debited(actor: Actor<'_>) -> AppError {
    error(actor, "ALREADY_DEBITED", SESSION_ALREADY_DEBITED)
}
