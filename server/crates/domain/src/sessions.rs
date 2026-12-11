//! Занятия — аналог `domain/sessions` (`Session`, `DbSessions`, `DbScheduledSession`, `AuditSessions`,
//! `AuditScheduledSession`) и usecases `createSession`, `rescheduleSession`.
//!
//! Занятие — экземпляр расписания группы или разовое, в одном из состояний: запланировано, проведено,
//! отменено. Переходы есть только у запланированного; переход пишет строку условием `status = 'scheduled'`,
//! поэтому устаревший экземпляр не отменит занятие, изменённое параллельно. Аудит — снимок после перехода,
//! как декораторы Kotlin. Проведение (`complete`) закрывает журнал посещаемости (`domain::attendance`).
//!
//! Скоуп — организация и текущий филиал через группу занятия: занятие группы другого филиала не найдено, а
//! разовое занятие создаётся только в группе текущего филиала (в Kotlin — любой группы организации,
//! server/README.md, раздел 4 часть b).

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::SessionStatus;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{EmployeeId, GroupId, HallId, SessionId};
use athletica_core::time::{LocalDate, LocalTime};
use i18n::attendance::{SESSION_JOURNAL_INCOMPLETE, SESSION_NOT_STARTED};
use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::attendance;
use crate::audit::{self, AuditAction};
use crate::events::{self, CompletedParticipant, DomainEvent};
use crate::groups;

/// Занятие, прочитанное из строки `sessions` (`SessionData`); состояние — [`SessionStatus`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Идентификатор.
    id: SessionId,
    /// Группа занятия.
    group_id: GroupId,
    /// Дата проведения.
    date: Date,
    /// Время начала.
    start_time: Time,
    /// Время окончания.
    end_time: Time,
    /// Зал.
    hall_id: HallId,
    /// Состояние.
    status: SessionStatus,
    /// Перенесено с даты или времени по расписанию.
    is_rescheduled: bool,
    /// Заметки.
    notes: Option<String>,
    /// Тренеры занятия.
    employee_ids: Vec<EmployeeId>,
    /// Состав тренеров заменён вручную на занятии.
    is_employee_assignment_overridden: bool,
}

/// Строка `sessions` с тренерами.
#[derive(sqlx::FromRow)]
struct SessionRow {
    /// Группа.
    group_id: GroupId,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Зал.
    hall_id: HallId,
    /// Состояние.
    status: SessionStatus,
    /// Перенесено.
    is_rescheduled: bool,
    /// Заметки.
    notes: Option<String>,
    /// Тренеры.
    employee_ids: Vec<Uuid>,
    /// Состав тренеров заменён.
    is_employee_assignment_overridden: bool,
}

/// Разовое занятие вне расписания — то, что задаёт человек при создании.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    /// Идентификатор, выданный клиентом.
    pub id: SessionId,
    /// Группа текущего филиала.
    pub group_id: GroupId,
    /// Дата.
    pub date: Date,
    /// Начало.
    pub start_time: Time,
    /// Окончание — позже начала.
    pub end_time: Time,
    /// Зал филиала группы.
    pub hall_id: HallId,
    /// Тренеры: состав из запроса как есть, не ручная замена состава.
    pub employee_ids: Vec<EmployeeId>,
    /// Заметки.
    pub notes: Option<String>,
}

/// Ошибка `INVALID_SESSION_TIME`, если окончание [end] не позже начала [start] (`ensureValidSessionTime`).
fn ensure_valid_time(start: Time, end: Time) -> Result<(), AppError> {
    athletica_core::ensure!(
        end > start,
        "INVALID_SESSION_TIME",
        "Время окончания должно быть позже времени начала"
    );
    Ok(())
}

/// Занятие [id] текущего филиала организации [ctx]; `SESSION_NOT_FOUND`, если его нет. В Kotlin
/// `DbSessions.byId` видит занятия всех филиалов организации.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: SessionId,
) -> Result<Session, AppError> {
    let row: Option<SessionRow> = sqlx::query_as(
        "SELECT s.group_id, s.date, s.start_time, s.end_time, s.hall_id, s.status, s.is_rescheduled,
                s.notes, s.is_employee_assignment_overridden,
                ARRAY(SELECT se.employee_id FROM session_employees se WHERE se.session_id = s.id) AS employee_ids
           FROM sessions s
           JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
          WHERE s.id = $1 AND s.org_id = $2 AND g.branch_id = $3",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(tx)
    .await?;
    let row = athletica_core::ensure_some!(row, "SESSION_NOT_FOUND", "Занятие не найдено");
    Ok(Session {
        id,
        group_id: row.group_id,
        date: row.date.to_jiff(),
        start_time: row.start_time.to_jiff(),
        end_time: row.end_time.to_jiff(),
        hall_id: row.hall_id,
        status: row.status,
        is_rescheduled: row.is_rescheduled,
        notes: row.notes,
        employee_ids: row.employee_ids.into_iter().map(EmployeeId).collect(),
        is_employee_assignment_overridden: row.is_employee_assignment_overridden,
    })
}

/// Создаёт разовое занятие [new] (`createSession`, `DbSessions.new`) и пишет аудит создания. Ошибки по порядку
/// Kotlin: окончание не позже начала — `INVALID_SESSION_TIME`, группы нет в текущем филиале —
/// `GROUP_NOT_FOUND`, тренер не из организации или без доступа к филиалу — `EMPLOYEE_NOT_FOUND`, зал не филиала
/// группы — `HALL_NOT_FOUND`, занятие с таким идентификатором уже есть — `SESSION_ALREADY_EXISTS`.
pub async fn create(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    new: NewSession,
) -> Result<Session, AppError> {
    ensure_valid_time(new.start_time, new.end_time)?;
    groups::require_group(ctx, tx, new.group_id).await?;
    let employee_ids = groups::coaches(ctx, tx, &new.employee_ids, ctx.branch_id).await?;
    groups::require_hall(ctx, tx, new.group_id, new.hall_id).await?;
    sqlx::query(
        "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id, notes)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(new.id)
    .bind(ctx.org_id)
    .bind(new.group_id)
    .bind(new.date.to_sqlx())
    .bind(new.start_time.to_sqlx())
    .bind(new.end_time.to_sqlx())
    .bind(new.hall_id)
    .bind(&new.notes)
    .execute(&mut *tx)
    .await
    .on_violation("sessions_pkey", || {
        AppError::domain("SESSION_ALREADY_EXISTS", "Занятие уже существует")
    })?;
    insert_employees(tx, new.id, &employee_ids).await?;
    let data = json!({
        "id": new.id,
        "groupId": new.group_id,
        "date": LocalDate(new.date),
        "startTime": LocalTime(new.start_time),
        "endTime": LocalTime(new.end_time),
        "hallId": new.hall_id,
        "employeeIds": employee_ids,
        "isManual": true,
    });
    audit::log(ctx, tx, AuditAction::Create, "session", new.id, Some(data)).await?;
    Ok(Session {
        id: new.id,
        group_id: new.group_id,
        date: new.date,
        start_time: new.start_time,
        end_time: new.end_time,
        hall_id: new.hall_id,
        status: SessionStatus::Scheduled,
        is_rescheduled: false,
        notes: new.notes,
        employee_ids,
        is_employee_assignment_overridden: false,
    })
}

/// Записывает тренеров [employee_ids] занятия [session_id]; проверены [`groups::coaches`].
async fn insert_employees(
    tx: &mut PgConnection,
    session_id: SessionId,
    employee_ids: &[EmployeeId],
) -> Result<(), AppError> {
    let raw: Vec<Uuid> = employee_ids.iter().map(|it| it.0).collect();
    sqlx::query(
        "INSERT INTO session_employees (session_id, employee_id) SELECT $1, e FROM unnest($2::uuid[]) AS e",
    )
    .bind(session_id)
    .bind(&raw)
    .execute(tx)
    .await?;
    Ok(())
}

impl Session {
    /// Идентификатор занятия.
    pub fn id(&self) -> SessionId {
        self.id
    }

    /// Состояние занятия.
    pub fn status(&self) -> SessionStatus {
        self.status
    }

    /// Отменяет занятие в момент [now] (`cancel`): публикует [`DomainEvent::SessionCancelled`] и пишет аудит;
    /// отметки журнала перестают учитываться. Не запланированное — `SESSION_CANNOT_CANCEL`.
    pub async fn cancel(
        self,
        ctx: &EmployeeCtx,
        tx: &mut Transaction<'_, Postgres>,
        now: Timestamp,
    ) -> Result<Self, AppError> {
        let error = || {
            AppError::domain(
                "SESSION_CANNOT_CANCEL",
                "Можно отменить только запланированное занятие",
            )
        };
        self.require_scheduled(error)?;
        let updated = sqlx::query(
            "UPDATE sessions SET status = 'cancelled', cancelled_at = $3
              WHERE id = $1 AND org_id = $2 AND status = 'scheduled'",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(now.to_sqlx())
        .execute(&mut **tx)
        .await?;
        require_transition(updated.rows_affected(), error)?;
        let event = DomainEvent::SessionCancelled {
            session_id: self.id,
            group_id: self.group_id,
            date: LocalDate(self.date),
            cancelled_by: ctx.employee.id,
        };
        events::publish(ctx.into(), tx, &event, now).await?;
        let cancelled = Self {
            status: SessionStatus::Cancelled,
            ..self
        };
        cancelled.log_update(ctx, tx).await?;
        Ok(cancelled)
    }

    /// Проводит занятие в момент [now] (`complete`): журнал закрывается, состав замораживается, публикуется
    /// [`DomainEvent::SessionCompleted`] с итоговыми отметками, пишется аудит. Ошибки по порядку Kotlin: не
    /// запланированное — `SESSION_CANNOT_COMPLETE`, начало ещё не наступило в поясе организации —
    /// `SESSION_NOT_STARTED`, есть неотмеченные участники — `SESSION_JOURNAL_INCOMPLETE`. Состав читается после
    /// перехода (строка занятия уже заблокирована), поэтому команда журнала, идущая параллельно, не проскочит
    /// между проверкой состава и закрытием.
    pub async fn complete(
        self,
        ctx: &EmployeeCtx,
        tx: &mut Transaction<'_, Postgres>,
        now: Timestamp,
    ) -> Result<Self, AppError> {
        let error = || {
            AppError::domain(
                "SESSION_CANNOT_COMPLETE",
                "Можно завершить только запланированное занятие",
            )
        };
        self.require_scheduled(error)?;
        let started: Option<bool> = sqlx::query_scalar(
            "SELECT (s.date + s.start_time) AT TIME ZONE o.timezone <= $3
               FROM sessions s
               JOIN organizations o ON o.id = s.org_id
              WHERE s.id = $1 AND s.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(now.to_sqlx())
        .fetch_optional(&mut **tx)
        .await?;
        athletica_core::ensure!(
            started == Some(true),
            "SESSION_NOT_STARTED",
            SESSION_NOT_STARTED.get(ctx.lang)
        );
        let updated = sqlx::query(
            "UPDATE sessions SET status = 'completed', completed_at = $3
              WHERE id = $1 AND org_id = $2 AND status = 'scheduled'",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(now.to_sqlx())
        .execute(&mut **tx)
        .await?;
        require_transition(updated.rows_affected(), error)?;
        let participants = attendance::roster(
            tx,
            self.id,
            self.group_id,
            self.date,
            SessionStatus::Scheduled,
        )
        .await?;
        let participants = participants
            .into_iter()
            .map(|it| match it.mark.presence() {
                Some(presence) => Ok(CompletedParticipant {
                    client_id: it.client_id,
                    kind: it.kind,
                    presence,
                    label_ids: it.mark.label_ids(),
                }),
                None => Err(AppError::domain(
                    "SESSION_JOURNAL_INCOMPLETE",
                    SESSION_JOURNAL_INCOMPLETE.get(ctx.lang),
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let event = DomainEvent::SessionCompleted {
            session_id: self.id,
            group_id: self.group_id,
            date: LocalDate(self.date),
            participants,
            completed_by: ctx.employee.id,
        };
        events::publish(ctx.into(), tx, &event, now).await?;
        let completed = Self {
            status: SessionStatus::Completed,
            ..self
        };
        completed.log_update(ctx, tx).await?;
        Ok(completed)
    }

    /// Переносит занятие на дату [date], время [start]..[end] в зал [hall_id] (`reschedule`), ставит признак
    /// переноса и пишет аудит. Ошибки по порядку Kotlin: окончание не позже начала — `INVALID_SESSION_TIME`,
    /// не запланированное — `SESSION_CANNOT_RESCHEDULE`, зал не филиала группы — `HALL_NOT_FOUND`.
    pub async fn reschedule(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        date: Date,
        start: Time,
        end: Time,
        hall_id: HallId,
    ) -> Result<Self, AppError> {
        ensure_valid_time(start, end)?;
        let error = || {
            AppError::domain(
                "SESSION_CANNOT_RESCHEDULE",
                "Можно перенести только запланированное занятие",
            )
        };
        self.require_scheduled(error)?;
        groups::require_hall(ctx, tx, self.group_id, hall_id).await?;
        let updated = sqlx::query(
            "UPDATE sessions
                SET date = $3, start_time = $4, end_time = $5, hall_id = $6, is_rescheduled = true
              WHERE id = $1 AND org_id = $2 AND status = 'scheduled'",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(date.to_sqlx())
        .bind(start.to_sqlx())
        .bind(end.to_sqlx())
        .bind(hall_id)
        .execute(&mut *tx)
        .await?;
        require_transition(updated.rows_affected(), error)?;
        let moved = Self {
            date,
            start_time: start,
            end_time: end,
            hall_id,
            is_rescheduled: true,
            ..self
        };
        moved.log_update(ctx, tx).await?;
        Ok(moved)
    }

    /// Заменяет тренеров занятия на [employee_ids] без повторов (`setEmployees`): состав считается заменённым
    /// вручную, сверка расписания его больше не трогает; пишет аудит. Не запланированное —
    /// `SESSION_CANNOT_ASSIGN_EMPLOYEES`, тренер не из организации или без доступа к филиалу группы —
    /// `EMPLOYEE_NOT_FOUND` (Kotlin чужих молча отбрасывает, server/README.md, раздел 4 часть b).
    pub async fn set_employees(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        employee_ids: &[EmployeeId],
    ) -> Result<Self, AppError> {
        let error = || {
            AppError::domain(
                "SESSION_CANNOT_ASSIGN_EMPLOYEES",
                "Можно назначить преподавателей только для запланированного занятия",
            )
        };
        self.require_scheduled(error)?;
        let employee_ids = groups::coaches(ctx, tx, employee_ids, ctx.branch_id).await?;
        let updated = sqlx::query(
            "UPDATE sessions SET is_employee_assignment_overridden = true
              WHERE id = $1 AND org_id = $2 AND status = 'scheduled'",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
        require_transition(updated.rows_affected(), error)?;
        sqlx::query("DELETE FROM session_employees WHERE session_id = $1")
            .bind(self.id)
            .execute(&mut *tx)
            .await?;
        insert_employees(tx, self.id, &employee_ids).await?;
        let assigned = Self {
            employee_ids,
            is_employee_assignment_overridden: true,
            ..self
        };
        assigned.log_update(ctx, tx).await?;
        Ok(assigned)
    }

    /// Ошибка [error], если занятие не запланировано (`scheduledOr`).
    fn require_scheduled(&self, error: impl FnOnce() -> AppError) -> Result<(), AppError> {
        if self.status == SessionStatus::Scheduled {
            Ok(())
        } else {
            Err(error())
        }
    }

    /// Снимок занятия для аудита изменения — поля `SessionSnapshot` Kotlin.
    fn snapshot(&self) -> Value {
        let status = match self.status {
            SessionStatus::Scheduled => "scheduled",
            SessionStatus::Completed => "completed",
            SessionStatus::Cancelled => "cancelled",
        };
        json!({
            "date": LocalDate(self.date),
            "hallId": self.hall_id,
            "status": status,
            "isRescheduled": self.is_rescheduled,
            "notes": self.notes,
            "employeeIds": self.employee_ids,
            "isEmployeeAssignmentOverridden": self.is_employee_assignment_overridden,
        })
    }

    /// Пишет аудит изменения со снимком после перехода (`AuditScheduledSession.logged`).
    async fn log_update(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "session",
            self.id,
            Some(self.snapshot()),
        )
        .await
    }
}

/// Отклоняет переход ошибкой [error], если строка не обновлена: занятие уже не запланировано — его изменили
/// параллельно (`requireTransition`).
fn require_transition(updated: u64, error: impl FnOnce() -> AppError) -> Result<(), AppError> {
    if updated == 1 { Ok(()) } else { Err(error()) }
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::{BranchId, OrgId, UserId};
    use athletica_core::testing::TestDb;
    use jiff::civil::{date, time};

    use super::*;

    /// Организация с филиалом контекста, залом и группой в нём и автором запроса в `employees`.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        hall: HallId,
        group: GroupId,
    }

    /// Момент действий в тестах.
    fn moment() -> Timestamp {
        "2026-12-07T09:00:00Z".parse().unwrap()
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            db.insert_employee(&ctx).await.unwrap();
            let mut fixture = Self {
                db,
                ctx,
                hall: HallId::generate(),
                group: GroupId::generate(),
            };
            fixture.branch(fixture.ctx.branch_id).await;
            fixture.hall = fixture.hall_in(fixture.ctx.branch_id).await;
            fixture.group = fixture.group_in(fixture.ctx.branch_id).await;
            fixture
        }

        async fn branch(&self, id: BranchId) {
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(format!("Филиал {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        async fn other_branch(&self) -> BranchId {
            let id = BranchId::generate();
            self.branch(id).await;
            id
        }

        async fn hall_in(&self, branch: BranchId) -> HallId {
            let id = HallId::generate();
            sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(branch)
                .bind(format!("Зал {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn group_in(&self, branch: BranchId) -> GroupId {
            let id = GroupId::generate();
            sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(branch)
                .bind(format!("Группа {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Сотрудник организации [org_id]; [branch] — доступ только к нему, `None` — ко всем.
        async fn employee(&self, org_id: OrgId, branch: Option<BranchId>) -> EmployeeId {
            let id = EmployeeId::generate();
            let user = UserId::generate();
            sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
                .bind(user)
                .bind(user.to_string())
                .execute(&self.db.pool)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO employees (id, org_id, user_id, name, all_branches_access) VALUES ($1, $2, $3, 'Тренер', $4)",
            )
            .bind(id)
            .bind(org_id)
            .bind(user)
            .bind(branch.is_none())
            .execute(&self.db.pool)
            .await
            .unwrap();
            if let Some(branch) = branch {
                sqlx::query(
                    "INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)",
                )
                .bind(id)
                .bind(branch)
                .execute(&self.db.pool)
                .await
                .unwrap();
            }
            id
        }

        fn new_session(&self, employee_ids: Vec<EmployeeId>) -> NewSession {
            NewSession {
                id: SessionId::generate(),
                group_id: self.group,
                date: date(2026, 12, 8),
                start_time: time(10, 0, 0, 0),
                end_time: time(11, 30, 0, 0),
                hall_id: self.hall,
                employee_ids,
                notes: None,
            }
        }

        /// Создаёт занятие [new] в своей транзакции.
        async fn create(&self, new: NewSession) -> Result<Session, AppError> {
            let mut tx = self.db.pool.begin().await.unwrap();
            let session = create(&self.ctx, &mut tx, new).await?;
            tx.commit().await.unwrap();
            Ok(session)
        }

        /// Занятие [id], каким его видит контекст фикстуры.
        async fn load(&self, id: SessionId) -> Session {
            let mut conn = self.db.pool.acquire().await.unwrap();
            by_id(&self.ctx, &mut conn, id).await.unwrap()
        }

        /// Снимки аудита занятия [id] в порядке записи: действие и данные.
        async fn audit(&self, id: SessionId) -> Vec<(String, Value)> {
            sqlx::query_as::<_, (String, sqlx::types::Json<Value>)>(
                "SELECT action_type, data FROM audit_logs WHERE entity_type = 'session' AND entity_id = $1 ORDER BY id",
            )
            .bind(id)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
            .into_iter()
            .map(|(action, data)| (action, data.0))
            .collect()
        }
    }

    #[tokio::test]
    async fn create_keeps_requested_coaches_and_audits_once() {
        let fixture = Fixture::new().await;
        let coach = fixture.employee(fixture.ctx.org_id, None).await;
        let new = NewSession {
            notes: Some("Открытое".into()),
            ..fixture.new_session(vec![coach, coach])
        };
        let id = new.id;
        let session = fixture.create(new.clone()).await.unwrap();
        assert_eq!(session, fixture.load(id).await);
        assert_eq!(session.employee_ids, vec![coach]);
        assert!(!session.is_employee_assignment_overridden);

        let error = fixture.create(new).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "SESSION_ALREADY_EXISTS: Занятие уже существует"
        );
        assert_eq!(
            fixture.audit(id).await,
            vec![(
                "create".to_owned(),
                json!({
                    "id": id, "groupId": fixture.group, "date": "2026-12-08", "startTime": "10:00",
                    "endTime": "11:30", "hallId": fixture.hall, "employeeIds": [coach], "isManual": true,
                })
            )]
        );
    }

    #[tokio::test]
    async fn create_rejects_bad_time_foreign_group_hall_and_coaches() {
        let fixture = Fixture::new().await;
        let north = fixture.other_branch().await;
        let invalid = NewSession {
            end_time: time(10, 0, 0, 0),
            ..fixture.new_session(vec![])
        };
        let error = fixture.create(invalid).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "INVALID_SESSION_TIME: Время окончания должно быть позже времени начала"
        );
        let foreign_group = NewSession {
            group_id: fixture.group_in(north).await,
            ..fixture.new_session(vec![])
        };
        assert_eq!(
            fixture.create(foreign_group).await.unwrap_err().code(),
            "GROUP_NOT_FOUND"
        );
        let foreign_hall = NewSession {
            hall_id: fixture.hall_in(north).await,
            ..fixture.new_session(vec![])
        };
        assert_eq!(
            fixture.create(foreign_hall).await.unwrap_err().code(),
            "HALL_NOT_FOUND"
        );
        let stranger = fixture.db.ctx().await.unwrap();
        for coach in [
            fixture.employee(fixture.ctx.org_id, Some(north)).await,
            fixture.employee(stranger.org_id, None).await,
        ] {
            let error = fixture
                .create(fixture.new_session(vec![coach]))
                .await
                .unwrap_err();
            assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND", "{coach}");
        }
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
            .fetch_one(&fixture.db.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn cancel_publishes_event_audits_and_happens_once() {
        let fixture = Fixture::new().await;
        let session = fixture.create(fixture.new_session(vec![])).await.unwrap();
        let id = session.id();
        let stale = fixture.load(id).await;

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let cancelled = session
            .cancel(&fixture.ctx, &mut tx, moment())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(cancelled.status(), SessionStatus::Cancelled);
        assert_eq!(fixture.load(id).await, cancelled);
        let cancelled_at: jiff_sqlx::Timestamp =
            sqlx::query_scalar("SELECT cancelled_at FROM sessions WHERE id = $1")
                .bind(id)
                .fetch_one(&fixture.db.pool)
                .await
                .unwrap();
        assert_eq!(cancelled_at.to_jiff(), moment());
        let events: Vec<(String, sqlx::types::Json<Value>)> =
            sqlx::query_as("SELECT event_type, payload FROM domain_events WHERE org_id = $1")
                .bind(fixture.ctx.org_id)
                .fetch_all(&fixture.db.pool)
                .await
                .unwrap();
        let [(event_type, payload)] = events.as_slice() else {
            panic!("{events:?}");
        };
        assert_eq!(event_type, "SessionCancelled");
        assert_eq!(
            payload.0,
            json!({
                "type": "SessionCancelled", "sessionId": id, "groupId": fixture.group,
                "date": "2026-12-08", "cancelledBy": fixture.ctx.employee.id,
            })
        );
        assert_eq!(
            fixture.audit(id).await.last().unwrap(),
            &(
                "update".to_owned(),
                json!({
                    "date": "2026-12-08", "hallId": fixture.hall, "status": "cancelled",
                    "isRescheduled": false, "notes": null, "employeeIds": [],
                    "isEmployeeAssignmentOverridden": false,
                })
            )
        );

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let again = fixture
            .load(id)
            .await
            .cancel(&fixture.ctx, &mut tx, moment())
            .await;
        assert_eq!(
            again.unwrap_err().to_string(),
            "SESSION_CANNOT_CANCEL: Можно отменить только запланированное занятие"
        );
        // устаревший экземпляр «запланированного» не проходит условие строки
        let stale = stale.cancel(&fixture.ctx, &mut tx, moment()).await;
        assert_eq!(stale.unwrap_err().code(), "SESSION_CANNOT_CANCEL");
    }

    #[tokio::test]
    async fn reschedule_moves_session_within_group_branch() {
        let fixture = Fixture::new().await;
        let session = fixture.create(fixture.new_session(vec![])).await.unwrap();
        let id = session.id();
        let north = fixture.other_branch().await;
        let foreign_hall = fixture.hall_in(north).await;
        let new_hall = fixture.hall_in(fixture.ctx.branch_id).await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let error = session
            .clone()
            .reschedule(
                &fixture.ctx,
                &mut tx,
                date(2026, 12, 9),
                time(9, 0, 0, 0),
                time(9, 0, 0, 0),
                new_hall,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "INVALID_SESSION_TIME");
        let error = session
            .clone()
            .reschedule(
                &fixture.ctx,
                &mut tx,
                date(2026, 12, 9),
                time(9, 0, 0, 0),
                time(10, 0, 0, 0),
                foreign_hall,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "HALL_NOT_FOUND");

        let moved = session
            .reschedule(
                &fixture.ctx,
                &mut tx,
                date(2026, 12, 9),
                time(9, 0, 0, 0),
                time(10, 0, 0, 0),
                new_hall,
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(fixture.load(id).await, moved);
        assert_eq!(
            (
                moved.date,
                moved.start_time,
                moved.end_time,
                moved.hall_id,
                moved.is_rescheduled
            ),
            (
                date(2026, 12, 9),
                time(9, 0, 0, 0),
                time(10, 0, 0, 0),
                new_hall,
                true
            )
        );
        assert_eq!(
            fixture.audit(id).await.last().unwrap().1["hallId"],
            json!(new_hall)
        );

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let cancelled = moved.cancel(&fixture.ctx, &mut tx, moment()).await.unwrap();
        let error = cancelled
            .reschedule(
                &fixture.ctx,
                &mut tx,
                date(2026, 12, 10),
                time(9, 0, 0, 0),
                time(10, 0, 0, 0),
                new_hall,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "SESSION_CANNOT_RESCHEDULE: Можно перенести только запланированное занятие"
        );
    }

    #[tokio::test]
    async fn set_employees_overrides_coaches_of_scheduled_session() {
        let fixture = Fixture::new().await;
        let coach = fixture.employee(fixture.ctx.org_id, None).await;
        let substitute = fixture
            .employee(fixture.ctx.org_id, Some(fixture.ctx.branch_id))
            .await;
        let session = fixture
            .create(fixture.new_session(vec![coach]))
            .await
            .unwrap();
        let id = session.id();
        let stranger = fixture.db.ctx().await.unwrap();
        let foreign = fixture.employee(stranger.org_id, None).await;

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let error = session
            .clone()
            .set_employees(&fixture.ctx, &mut tx, &[substitute, foreign])
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND");
        let assigned = session
            .set_employees(&fixture.ctx, &mut tx, &[substitute, substitute])
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(fixture.load(id).await, assigned);
        assert_eq!(
            (
                assigned.employee_ids.clone(),
                assigned.is_employee_assignment_overridden
            ),
            (vec![substitute], true)
        );

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let cancelled = assigned
            .cancel(&fixture.ctx, &mut tx, moment())
            .await
            .unwrap();
        let error = cancelled
            .set_employees(&fixture.ctx, &mut tx, &[coach])
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "SESSION_CANNOT_ASSIGN_EMPLOYEES: Можно назначить преподавателей только для запланированного занятия"
        );
    }

    #[tokio::test]
    async fn session_of_other_branch_or_org_is_not_found() {
        let fixture = Fixture::new().await;
        let session = fixture.create(fixture.new_session(vec![])).await.unwrap();
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let other_branch = EmployeeCtx {
            branch_id: fixture.other_branch().await,
            ..fixture.ctx.clone()
        };
        let stranger = fixture.db.ctx().await.unwrap();
        for ctx in [other_branch, stranger] {
            let error = by_id(&ctx, &mut conn, session.id()).await.unwrap_err();
            assert_eq!(error.to_string(), "SESSION_NOT_FOUND: Занятие не найдено");
        }
    }
}
