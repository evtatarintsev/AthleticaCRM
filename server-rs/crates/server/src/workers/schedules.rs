//! Ежедневная сверка занятий всех организаций с расписанием — аналог `syncSchedulesDaily` и `Di.syncAllSchedules`
//! (`Application.kt`). Сверка приводит занятия в соответствие независимо от того, выполнялась ли она при
//! изменении расписания.

use std::sync::Arc;
use std::time::Duration;

use athletica_core::auth::Actor;
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use domain::{org, schedule_sync};
use sqlx::PgPool;

use super::Job;

/// Имя задачи — оно же в `jobs/run`.
pub const JOB: &str = "schedule-sync";

/// Пауза между проходами.
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// Периодическая задача [`JOB`] над базой [db] с часами [clock].
pub fn job(db: &PgPool, clock: &Arc<dyn Clock>) -> Job {
    let (db, clock) = (db.clone(), clock.clone());
    Job {
        name: JOB,
        interval: INTERVAL,
        run: Box::new(move || {
            let (db, clock) = (db.clone(), clock.clone());
            Box::pin(async move { sync_all(&db, clock.as_ref()).await })
        }),
    }
}

/// Один проход сверки по всем организациям с группами; ошибка одной организации пишется в лог и не
/// останавливает остальные.
pub async fn sync_all(db: &PgPool, clock: &dyn Clock) -> Result<(), AppError> {
    let org_ids = schedule_sync::orgs_with_groups(&mut *db.acquire().await?).await?;
    for org_id in org_ids {
        if let Err(err) = sync(db, clock, org_id).await {
            tracing::error!("Failed to sync schedule for org {org_id}: {err:#}");
        }
    }
    Ok(())
}

/// Сверяет занятия организации [org_id] с расписанием на её сегодняшнюю дату в отдельной транзакции.
async fn sync(db: &PgPool, clock: &dyn Clock, org_id: OrgId) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let system = org::system_ctx(&mut tx, org_id).await?;
    let today = org::today_of(Actor::System(&system), &mut tx, clock.now()).await?;
    schedule_sync::sync(org_id, &mut tx, today).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::{BranchId, GroupId, HallId};
    use domain::testing::MembershipFixture;
    use jiff::civil::{Date, date};

    use super::*;
    use crate::workers::Workers;
    use crate::workers::testing::{SettableClock, StubMailbox};

    /// Слот по понедельникам 10:00–11:00 группы [group] организации [org_id] в зале [hall], действующий с 01.10.2026.
    async fn monday_slot(db: &PgPool, org_id: OrgId, group: GroupId, hall: HallId) {
        sqlx::query(
            "INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
             VALUES ($1, $2, 'MONDAY', '10:00', '11:00', $3, '[2026-10-01,)'::daterange)",
        )
        .bind(org_id)
        .bind(group)
        .bind(hall)
        .execute(db)
        .await
        .unwrap();
    }

    /// Даты занятий организации [org_id].
    async fn dates(db: &PgPool, org_id: OrgId) -> Vec<Date> {
        let rows: Vec<jiff_sqlx::Date> =
            sqlx::query_scalar("SELECT date FROM sessions WHERE org_id = $1 ORDER BY date")
                .bind(org_id)
                .fetch_all(db)
                .await
                .unwrap();
        rows.into_iter().map(|it| it.to_jiff()).collect()
    }

    #[tokio::test]
    async fn job_restores_sessions_of_every_org_from_its_local_today() {
        let f = MembershipFixture::new().await.unwrap();
        let db = &f.db.pool;
        monday_slot(db, f.ctx.org_id, f.group_id, f.hall_id).await;
        let (other, other_group) = f.other_org().await.unwrap();
        let other_hall = HallId::generate();
        let other_branch: BranchId = other.branch_id;
        sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Зал')")
            .bind(other_hall)
            .bind(other.org_id)
            .bind(other_branch)
            .execute(db)
            .await
            .unwrap();
        monday_slot(db, other.org_id, other_group, other_hall).await;
        sqlx::query("UPDATE organizations SET timezone = 'Pacific/Honolulu' WHERE id = $1")
            .bind(other.org_id)
            .execute(db)
            .await
            .unwrap();
        // 20.10 06:00 UTC: в UTC уже вторник, в Гонолулу (UTC−10) ещё понедельник 19.10
        let clock = SettableClock::new("2026-10-20T06:00:00Z".parse().unwrap());
        let workers = Workers::new(db.clone(), clock, Arc::new(StubMailbox::default()));

        workers.run_job_once(JOB).await.unwrap();

        let own = dates(db, f.ctx.org_id).await;
        assert_eq!(own.first(), Some(&date(2026, 10, 26)));
        assert_eq!(own.last(), Some(&date(2027, 1, 18)));
        assert_eq!(own.len(), 13);
        let foreign = dates(db, other.org_id).await;
        assert_eq!(foreign.first(), Some(&date(2026, 10, 19)));
        assert_eq!(foreign.last(), Some(&date(2027, 1, 18)));

        sqlx::query("DELETE FROM sessions WHERE org_id = $1 AND date > '2026-11-01'")
            .bind(f.ctx.org_id)
            .execute(db)
            .await
            .unwrap();
        workers.run_job_once(JOB).await.unwrap();
        assert_eq!(dates(db, f.ctx.org_id).await, own);
    }

    #[tokio::test]
    async fn failure_of_one_org_does_not_stop_others() {
        let f = MembershipFixture::new().await.unwrap();
        let db = &f.db.pool;
        monday_slot(db, f.ctx.org_id, f.group_id, f.hall_id).await;
        let (other, other_group) = f.other_org().await.unwrap();
        let other_hall = HallId::generate();
        sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Зал')")
            .bind(other_hall)
            .bind(other.org_id)
            .bind(other.branch_id)
            .execute(db)
            .await
            .unwrap();
        monday_slot(db, other.org_id, other_group, other_hall).await;
        // Первая по порядку обхода организация падает на вставке занятий.
        let (broken, healthy) = if f.ctx.org_id < other.org_id {
            (f.ctx.org_id, other.org_id)
        } else {
            (other.org_id, f.ctx.org_id)
        };
        sqlx::raw_sql(&format!(
            "CREATE FUNCTION fail_sessions() RETURNS trigger LANGUAGE plpgsql
                 AS $$ BEGIN RAISE EXCEPTION 'сбой сверки'; END $$;
             CREATE TRIGGER fail_sessions BEFORE INSERT ON sessions FOR EACH ROW
                 WHEN (NEW.org_id = '{broken}') EXECUTE FUNCTION fail_sessions();"
        ))
        .execute(db)
        .await
        .unwrap();
        let clock = SettableClock::new("2026-10-20T06:00:00Z".parse().unwrap());

        sync_all(db, clock.as_ref()).await.unwrap();

        assert!(dates(db, broken).await.is_empty());
        assert_eq!(dates(db, healthy).await.len(), 13);
    }
}
