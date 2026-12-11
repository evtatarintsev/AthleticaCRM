//! Раздел 4 «Группы и расписание», часть «Посещаемость» — реализация `AttendanceApi` (аналог
//! `attendanceApi` в `routes/AttendanceRoutes.kt`).
//!
//! Команда открывает транзакцию, меняет журнал `domain::attendance` или проводит занятие `domain::sessions` и в
//! той же транзакции читает обновлённый журнал `read::attendance`, чтобы карточка занятия не делала повторный
//! запрос. «Сейчас» — `self.clock.now()`; дата организации из него считается в SQL в её поясе.

use std::sync::Arc;

use api::generated::attendance::{AttendanceApi, attendance_routes};
use api::generated::models::{
    ClientAttendanceResponse, CompleteSessionRequest, GroupAttendanceResponse,
    JournalParticipantRequest, MarkAttendanceRequest, MarkRemainingAbsentRequest,
    SessionDebitPreviewResponse, SessionJournalResponse,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, GroupId, SessionId};
use athletica_core::time::LocalDate;
use axum::Router;
use domain::attendance::{self, AttendanceMark};
use domain::sessions;
use i18n::attendance::{ATTENDANCE_PERIOD_TOO_LONG, INVALID_ATTENDANCE_PERIOD};
use jiff::civil::Date;
use sqlx::{Postgres, Transaction};

use crate::state::AppState;

/// Предельная длина периода отчёта о посещаемости в днях, включая обе границы (`MAX_ATTENDANCE_PERIOD_DAYS`).
const MAX_ATTENDANCE_PERIOD_DAYS: i32 = 366;

/// Маршруты посещаемости над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    attendance_routes(state.clone(), state.clone())
}

impl AppState {
    /// Применяет команду [command] к журналу занятия [session_id] в одной транзакции и отвечает обновлённым
    /// журналом.
    async fn journal_command<F>(
        &self,
        ctx: &EmployeeCtx,
        session_id: SessionId,
        command: F,
    ) -> Result<SessionJournalResponse, AppError>
    where
        F: AsyncFnOnce(
            &attendance::SessionJournal,
            &mut Transaction<'_, Postgres>,
        ) -> Result<(), AppError>,
    {
        let mut tx = self.db.begin().await?;
        let journal = attendance::by_id(ctx, &mut tx, session_id).await?;
        command(&journal, &mut tx).await?;
        let response =
            read::attendance::session_journal(ctx, &mut tx, session_id, self.clock.now()).await?;
        tx.commit().await?;
        Ok(response)
    }
}

impl AttendanceApi for AppState {
    async fn client(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        client_id: ClientId,
        from: LocalDate,
        to: LocalDate,
    ) -> Result<ClientAttendanceResponse, AppError> {
        check_attendance_period(&ctx, from.0, to.0)?;
        let mut conn = self.db.acquire().await?;
        read::attendance::client_attendance(&ctx, &mut conn, client_id, from.0, to.0).await
    }

    async fn group(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        group_id: GroupId,
        from: LocalDate,
        to: LocalDate,
    ) -> Result<GroupAttendanceResponse, AppError> {
        check_attendance_period(&ctx, from.0, to.0)?;
        let mut conn = self.db.acquire().await?;
        read::attendance::group_attendance(&ctx, &mut conn, group_id, from.0, to.0).await
    }

    async fn complete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CompleteSessionRequest,
    ) -> Result<SessionJournalResponse, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        sessions::by_id(&ctx, &mut tx, body.session_id)
            .await?
            .complete(&ctx, &mut tx, now)
            .await?;
        let response =
            read::attendance::session_journal(&ctx, &mut tx, body.session_id, now).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn debit_preview(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        session_id: SessionId,
    ) -> Result<SessionDebitPreviewResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::attendance::debit_preview(&ctx, &mut conn, session_id, self.clock.now()).await
    }

    async fn journal(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        session_id: SessionId,
    ) -> Result<SessionJournalResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::attendance::session_journal(&ctx, &mut conn, session_id, self.clock.now()).await
    }

    async fn journal_add_participant(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: JournalParticipantRequest,
    ) -> Result<SessionJournalResponse, AppError> {
        self.journal_command(&ctx, body.session_id, async |journal, tx| {
            journal.add_one_time(&ctx, tx, body.client_id).await
        })
        .await
    }

    async fn journal_mark(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MarkAttendanceRequest,
    ) -> Result<SessionJournalResponse, AppError> {
        let mark = AttendanceMark::from(body.presence, &body.label_ids)?;
        let now = self.clock.now();
        self.journal_command(&ctx, body.session_id, async |journal, tx| {
            journal.mark(&ctx, tx, body.client_id, &mark, now).await
        })
        .await
    }

    async fn journal_mark_remaining_absent(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MarkRemainingAbsentRequest,
    ) -> Result<SessionJournalResponse, AppError> {
        let now = self.clock.now();
        self.journal_command(&ctx, body.session_id, async |journal, tx| {
            journal
                .mark_remaining_absent(&ctx, tx, body.label_id, now)
                .await
        })
        .await
    }

    async fn journal_remove_participant(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: JournalParticipantRequest,
    ) -> Result<SessionJournalResponse, AppError> {
        self.journal_command(&ctx, body.session_id, async |journal, tx| {
            journal.remove_one_time(&ctx, tx, body.client_id).await
        })
        .await
    }
}

/// Проверяет период отчёта [from]..[to] (`ensureAttendancePeriod`): конец не раньше начала
/// (`INVALID_ATTENDANCE_PERIOD`) и не длиннее [`MAX_ATTENDANCE_PERIOD_DAYS`] дней (`ATTENDANCE_PERIOD_TOO_LONG`).
fn check_attendance_period(ctx: &EmployeeCtx, from: Date, to: Date) -> Result<(), AppError> {
    athletica_core::ensure!(
        to >= from,
        "INVALID_ATTENDANCE_PERIOD",
        INVALID_ATTENDANCE_PERIOD.get(ctx.lang)
    );
    athletica_core::ensure!(
        (to - from).get_days() < MAX_ATTENDANCE_PERIOD_DAYS,
        "ATTENDANCE_PERIOD_TOO_LONG",
        ATTENDANCE_PERIOD_TOO_LONG.get(ctx.lang)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use api::generated::models::JournalParticipantSchema;
    use athletica_core::clock::TestClock;
    use athletica_core::enums::{AttendancePresence, SessionStatus};
    use athletica_core::ids::{GroupId, HallId};
    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use jiff::civil::date;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `AttendanceApi` по спеке.
    const OPERATIONS: [(Method, &str); 9] = [
        (Method::GET, "/api/attendance/client"),
        (Method::GET, "/api/attendance/group"),
        (Method::POST, "/api/sessions/complete"),
        (Method::GET, "/api/sessions/debit-preview"),
        (Method::GET, "/api/sessions/journal"),
        (Method::POST, "/api/sessions/journal/add-participant"),
        (Method::POST, "/api/sessions/journal/mark"),
        (Method::POST, "/api/sessions/journal/mark-remaining-absent"),
        (Method::POST, "/api/sessions/journal/remove-participant"),
    ];

    fn call() -> Call {
        Call::new(axum::http::Request::new(Body::empty())).0
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let config = Config::from_lookup(|_| None).unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let app = crate::app(Arc::new(AppState::new(&config, db).unwrap()));
        for (method, path) in OPERATIONS {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let status = app.clone().oneshot(request).await.unwrap().status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    #[test]
    fn attendance_period_is_at_most_a_year() {
        let ctx = athletica_core::testing::employee_ctx(athletica_core::ids::OrgId::generate());
        // 366 дней включительно — предел, как `daysUntil + 1 > 366` в Kotlin
        assert!(check_attendance_period(&ctx, date(2026, 1, 1), date(2027, 1, 1)).is_ok());
        let error = check_attendance_period(&ctx, date(2026, 1, 1), date(2027, 1, 2)).unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_PERIOD_TOO_LONG");
        let error = check_attendance_period(&ctx, date(2026, 1, 2), date(2026, 1, 1)).unwrap_err();
        assert_eq!(error.code(), "INVALID_ATTENDANCE_PERIOD");
    }

    #[tokio::test]
    async fn mark_and_complete_answer_updated_journal_at_clock_moment() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let (hall, group, session, client) = (
            HallId::generate(),
            GroupId::generate(),
            SessionId::generate(),
            ClientId::generate(),
        );
        sqlx::raw_sql(&format!(
            "UPDATE organizations SET timezone = 'Asia/Vladivostok' WHERE id = '{org}';
             INSERT INTO branches (id, org_id, name) VALUES ('{branch}', '{org}', 'Центр');
             INSERT INTO halls (id, org_id, branch_id, name) VALUES ('{hall}', '{org}', '{branch}', 'Зал');
             INSERT INTO groups (id, org_id, branch_id, name) VALUES ('{group}', '{org}', '{branch}', 'Утро');
             INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id)
             VALUES ('{session}', '{org}', '{group}', '2036-12-07', '10:00', '11:00', '{hall}');
             INSERT INTO clients (id, org_id, name, gender) VALUES ('{client}', '{org}', 'Анна', 'MALE');
             INSERT INTO enrollments (client_id, group_id, enrolled_at)
             VALUES ('{client}', '{group}', '2026-01-01T00:00:00Z');",
            org = ctx.org_id,
            branch = ctx.branch_id,
        ))
        .execute(&db.pool)
        .await
        .unwrap();
        let config = Config::from_lookup(|_| None).unwrap();
        let clock = Arc::new(TestClock::new());
        // 10:00 7 декабря во Владивостоке (UTC+10) — 00:00 UTC; год в будущем: TestClock не идёт назад
        clock.set("2036-12-06T23:59:00Z".parse().unwrap()).unwrap();
        let state = AppState {
            clock: clock.clone(),
            ..AppState::new(&config, db.pool.clone()).unwrap()
        };

        let journal = state
            .journal_mark(
                &mut call(),
                ctx.clone(),
                MarkAttendanceRequest {
                    session_id: session,
                    client_id: client,
                    presence: Some(AttendancePresence::Present),
                    label_ids: vec![],
                },
            )
            .await
            .unwrap();
        assert!(!journal.has_started);
        assert_eq!(
            journal
                .participants
                .iter()
                .map(|it: &JournalParticipantSchema| it.presence)
                .collect::<Vec<_>>(),
            [Some(AttendancePresence::Present)]
        );
        let error = state
            .complete(
                &mut call(),
                ctx.clone(),
                CompleteSessionRequest {
                    session_id: session,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_NOT_STARTED");

        clock.set("2036-12-07T00:00:00Z".parse().unwrap()).unwrap();
        let journal = state
            .complete(
                &mut call(),
                ctx,
                CompleteSessionRequest {
                    session_id: session,
                },
            )
            .await
            .unwrap();
        assert!(journal.has_started);
        assert_eq!(journal.status, SessionStatus::Completed);
    }
}
