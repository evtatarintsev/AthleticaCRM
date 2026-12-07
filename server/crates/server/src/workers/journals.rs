//! Задача «Закрыть журнал» по занятиям, журнал которых не закрыт за окно из настроек контроля посещаемости, —
//! аналог `OverdueJournalScheduler`.
//!
//! Один SQL выбирает по всем организациям запланированные занятия, срок задачи которых (окончание по расписанию
//! в поясе организации плюс окно) наступил за последние [`LOOKBACK`]; давние незакрытые занятия задачу не
//! получают. Каждое занятие обрабатывается в своей транзакции от имени системы: сначала занимается в
//! `session_overdue_tasks`, и только при успехе создаётся задача — по занятию не больше одной задачи.

use std::sync::Arc;
use std::time::Duration;

use athletica_core::auth::Actor;
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, SessionId, TaskId};
use athletica_core::time::LocalTime;
use athletica_core::values::NonBlankName;
use domain::attendance_control::reserve_overdue_journal_task;
use domain::org::{self, JournalCloseDelay};
use domain::tasks::{self, TaskFields};
use i18n::localized_date;
use i18n::tasks::{overdue_journal_task_description, overdue_journal_task_title};
use jiff::SignedDuration;
use jiff::tz::TimeZone;
use sqlx::PgPool;

use super::Job;

/// Имя задачи — оно же в `jobs/run`.
pub const JOB: &str = "overdue-journals";

/// Пауза между проходами.
const INTERVAL: Duration = Duration::from_secs(5 * 60);

/// Насколько давно может наступить срок задачи, чтобы она ещё создавалась.
const LOOKBACK: SignedDuration = SignedDuration::from_hours(24);

/// Периодическая задача [`JOB`] над базой [db] с часами [clock].
pub fn job(db: &PgPool, clock: &Arc<dyn Clock>) -> Job {
    let (db, clock) = (db.clone(), clock.clone());
    Job {
        name: JOB,
        interval: INTERVAL,
        run: Box::new(move || {
            let (db, clock) = (db.clone(), clock.clone());
            Box::pin(async move { process_due(&db, clock.as_ref()).await })
        }),
    }
}

/// Один проход (`OverdueJournalScheduler.processDue`): создаёт задачи по всем занятиям, срок задачи которых
/// наступил; ошибка одного занятия пишется в лог и не останавливает остальные.
pub async fn process_due(db: &PgPool, clock: &dyn Clock) -> Result<(), AppError> {
    let now = clock.now();
    let earliest = now
        - SignedDuration::from_mins(i64::from(JournalCloseDelay::MAX_MINUTES))
        - LOOKBACK
        - SignedDuration::from_hours(48);
    let from_date = earliest.to_zoned(TimeZone::UTC).date();
    let due =
        read::sessions::due_journal_sessions(&mut *db.acquire().await?, now, from_date, LOOKBACK)
            .await?;
    for (org_id, session_id) in due {
        if let Err(err) = process_candidate(db, clock, org_id, session_id).await {
            tracing::error!("Ошибка создания задачи по занятию {session_id}: {err:#}");
        }
    }
    Ok(())
}

/// Резервирует задачу по занятию [session_id] организации [org_id] и создаёт её без исполнителя и автора
/// (`OverdueJournalScheduler.processCandidate`); срок не наступил или задача уже была — ничего не меняет.
async fn process_candidate(
    db: &PgPool,
    clock: &dyn Clock,
    org_id: OrgId,
    session_id: SessionId,
) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let system = org::system_ctx(&mut tx, org_id).await?;
    let actor = Actor::System(&system);
    let task_id = TaskId::generate();
    let now = clock.now();
    let Some(session) =
        reserve_overdue_journal_task(&system, &mut tx, session_id, task_id, now, LOOKBACK).await?
    else {
        return Ok(());
    };
    let lang = actor.lang();
    let time = format!(
        "{} {}–{}",
        localized_date(session.date, lang),
        LocalTime(session.start_time),
        LocalTime(session.end_time)
    );
    let fields = TaskFields {
        title: NonBlankName::try_from(overdue_journal_task_title(lang, &session.group_name))?,
        description: overdue_journal_task_description(lang, &session.group_name, &time),
        client_id: None,
        due_date: None,
        due_date_end: None,
    };
    tasks::create(actor, &mut tx, task_id, fields, now).await?;
    tx.commit().await?;
    Ok(())
}

/// Организация в `Asia/Yekaterinburg` (UTC+5): занятие 17.10 18:00–19:00 по местному времени заканчивается в
/// 14:00 UTC, срок задачи по умолчанию — 16:00 UTC.
#[cfg(test)]
mod tests {
    use domain::testing::MembershipFixture;
    use jiff::civil::{Date, date};
    use uuid::Uuid;

    use super::*;
    use crate::workers::testing::SettableClock;

    /// Окружение: организация в Екатеринбурге и часы.
    struct Env {
        /// Организация, группа «Дети 7–9» и зал.
        f: MembershipFixture,
        /// Часы планировщика.
        clock: Arc<SettableClock>,
    }

    /// Задача организации: заголовок, описание, исполнитель и автор.
    type TaskRow = (String, String, Option<Uuid>, Option<Uuid>);

    impl Env {
        /// Фикстура абонементов в поясе Екатеринбурга с часами на полночь 17.10.2026 UTC.
        async fn new() -> Self {
            let f = MembershipFixture::new().await.unwrap();
            sqlx::query("UPDATE organizations SET timezone = 'Asia/Yekaterinburg' WHERE id = $1")
                .bind(f.ctx.org_id)
                .execute(&f.db.pool)
                .await
                .unwrap();
            let clock = SettableClock::new("2026-10-17T00:00:00Z".parse().unwrap());
            Self { f, clock }
        }

        /// Занятие группы фикстуры [day] 18:00–19:00 со статусом [status].
        async fn session(&self, day: Date, status: &str) -> SessionId {
            let id = self
                .f
                .session_in(self.f.group_id, day, status)
                .await
                .unwrap();
            sqlx::query(
                "UPDATE sessions SET start_time = '18:00', end_time = '19:00' WHERE id = $1",
            )
            .bind(id)
            .execute(&self.f.db.pool)
            .await
            .unwrap();
            id
        }

        /// Настройки контроля посещаемости: задачи [enabled], окно [minutes].
        async fn settings(&self, enabled: bool, minutes: i32) {
            sqlx::query(
                "INSERT INTO attendance_control_settings (org_id, overdue_task_enabled, overdue_task_delay_minutes)
                 VALUES ($1, $2, $3)
                 ON CONFLICT (org_id) DO UPDATE
                 SET overdue_task_enabled = EXCLUDED.overdue_task_enabled,
                     overdue_task_delay_minutes = EXCLUDED.overdue_task_delay_minutes",
            )
            .bind(self.f.ctx.org_id)
            .bind(enabled)
            .bind(minutes)
            .execute(&self.f.db.pool)
            .await
            .unwrap();
        }

        /// Проход планировщика в момент [instant].
        async fn at(&self, instant: &str) {
            self.clock.set(instant.parse().unwrap());
            process_due(&self.f.db.pool, self.clock.as_ref())
                .await
                .unwrap();
        }

        /// Задачи организации.
        async fn tasks(&self) -> Vec<TaskRow> {
            sqlx::query_as(
                "SELECT title, description, assignee_id, created_by FROM tasks WHERE org_id = $1",
            )
            .bind(self.f.ctx.org_id)
            .fetch_all(&self.f.db.pool)
            .await
            .unwrap()
        }
    }

    fn oct(day: i8) -> Date {
        date(2026, 10, day)
    }

    #[tokio::test]
    async fn task_without_assignee_from_system_after_window() {
        let env = Env::new().await;
        sqlx::query("UPDATE groups SET name = 'Йога' WHERE id = $1")
            .bind(env.f.group_id)
            .execute(&env.f.db.pool)
            .await
            .unwrap();
        env.session(oct(17), "scheduled").await;

        env.at("2026-10-17T15:59:59Z").await;
        assert!(env.tasks().await.is_empty(), "до истечения окна задачи нет");
        env.at("2026-10-17T16:00:00Z").await;

        let tasks = env.tasks().await;
        assert_eq!(tasks.len(), 1);
        let (title, description, assignee, author) = &tasks[0];
        assert_eq!(title, "Закрыть журнал: Йога");
        assert_eq!(
            description,
            "Занятие группы «Йога» 17.10.2026 18:00–19:00 прошло, но журнал посещаемости не закрыт. \
             Отметьте посещаемость и проведите занятие."
        );
        assert_eq!((assignee, author), (&None, &None));
    }

    #[tokio::test]
    async fn completed_and_cancelled_sessions_get_no_task() {
        let env = Env::new().await;
        env.session(oct(17), "completed").await;
        env.session(oct(17), "cancelled").await;

        env.at("2026-10-17T17:00:00Z").await;

        assert!(env.tasks().await.is_empty());
    }

    #[tokio::test]
    async fn repeated_pass_creates_no_second_task_even_after_deleting_first() {
        let env = Env::new().await;
        env.session(oct(17), "scheduled").await;

        env.at("2026-10-17T16:00:00Z").await;
        env.at("2026-10-17T16:05:00Z").await;
        assert_eq!(env.tasks().await.len(), 1);

        sqlx::query("DELETE FROM tasks WHERE org_id = $1")
            .bind(env.f.ctx.org_id)
            .execute(&env.f.db.pool)
            .await
            .unwrap();
        env.at("2026-10-17T16:10:00Z").await;
        assert!(env.tasks().await.is_empty());
    }

    #[tokio::test]
    async fn parallel_passes_create_one_task() {
        let env = Env::new().await;
        env.session(oct(17), "scheduled").await;
        env.clock.set("2026-10-17T17:00:00Z".parse().unwrap());

        let pool = &env.f.db.pool;
        let clock = env.clock.as_ref();
        let (first, second) = tokio::join!(process_due(pool, clock), process_due(pool, clock));
        first.unwrap();
        second.unwrap();

        assert_eq!(env.tasks().await.len(), 1);
    }

    #[tokio::test]
    async fn reservation_rechecks_reschedule_switch_off_and_new_window() {
        let env = Env::new().await;
        let id = env.session(oct(17), "scheduled").await;
        env.clock.set("2026-10-17T16:00:00Z".parse().unwrap());
        let candidate = read::sessions::due_journal_sessions(
            &mut env.f.db.pool.acquire().await.unwrap(),
            env.clock.now(),
            oct(17),
            LOOKBACK,
        )
        .await
        .unwrap();
        assert_eq!(candidate, [(env.f.ctx.org_id, id)]);
        let process =
            || process_candidate(&env.f.db.pool, env.clock.as_ref(), env.f.ctx.org_id, id);

        sqlx::query("UPDATE sessions SET end_time = '20:00' WHERE id = $1")
            .bind(id)
            .execute(&env.f.db.pool)
            .await
            .unwrap();
        process().await.unwrap();
        assert!(env.tasks().await.is_empty());

        sqlx::query("UPDATE sessions SET end_time = '19:00' WHERE id = $1")
            .bind(id)
            .execute(&env.f.db.pool)
            .await
            .unwrap();
        env.settings(false, 120).await;
        process().await.unwrap();
        assert!(env.tasks().await.is_empty());

        env.settings(true, 180).await;
        process().await.unwrap();
        assert!(env.tasks().await.is_empty());
    }

    #[tokio::test]
    async fn disabled_task_is_not_created_and_window_comes_from_settings() {
        let env = Env::new().await;
        env.settings(false, 120).await;
        env.session(oct(17), "scheduled").await;
        env.at("2026-10-17T17:00:00Z").await;
        assert!(env.tasks().await.is_empty());

        env.settings(true, 30).await;
        env.at("2026-10-17T14:29:00Z").await;
        assert!(env.tasks().await.is_empty());
        env.at("2026-10-17T14:30:00Z").await;
        assert_eq!(env.tasks().await.len(), 1);
    }

    #[tokio::test]
    async fn old_unclosed_session_gets_no_task() {
        let env = Env::new().await;
        env.session(oct(10), "scheduled").await;
        env.session(oct(16), "scheduled").await;

        env.at("2026-10-17T15:00:00Z").await;

        let tasks = env.tasks().await;
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].1.contains("16.10.2026"), "{}", tasks[0].1);
    }

    #[tokio::test]
    async fn sessions_of_every_org_get_tasks_of_their_org() {
        let env = Env::new().await;
        env.session(oct(17), "scheduled").await;
        let (other, group) = env.f.other_org().await.unwrap();
        let foreign = env.f.session_in(group, oct(17), "scheduled").await.unwrap();
        sqlx::query("UPDATE sessions SET org_id = $1 WHERE id = $2")
            .bind(other.org_id)
            .bind(foreign)
            .execute(&env.f.db.pool)
            .await
            .unwrap();

        env.at("2026-10-17T20:00:00Z").await;

        assert_eq!(env.tasks().await.len(), 1);
        let (org, title): (OrgId, String) = sqlx::query_as(
            "SELECT t.org_id, t.title FROM tasks t JOIN session_overdue_tasks o ON o.task_id = t.id
              WHERE o.session_id = $1",
        )
        .bind(foreign)
        .fetch_one(&env.f.db.pool)
        .await
        .unwrap();
        assert_eq!(
            (org, title.as_str()),
            (other.org_id, "Закрыть журнал: Чужая")
        );
    }
}
