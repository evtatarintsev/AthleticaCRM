//! Раздел 4 «Группы и расписание», часть «Занятия, расписание, главная» — реализации `SessionsApi`,
//! `ScheduleApi` и `HomeApi` (аналоги `routes/SessionsRoutes.kt`, `ScheduleRoutes.kt`, `HomeRoutes.kt`).
//!
//! Команда открывает транзакцию, меняет агрегат `domain::sessions` и в той же транзакции читает карточку
//! `read::sessions`. «Сегодня» главной — `domain::org::today` по `Clock`, «сейчас» — `self.clock.now()`.
//! Проведение занятия и журнал (`AttendanceApi`) — [`crate::attendance`].

use std::sync::Arc;

use api::generated::home::{HomeApi, home_routes};
use api::generated::models::{
    CreateSessionRequest, RescheduleSessionRequest, ScheduleListRequest, ScheduleListResponse,
    SessionDetailResponse, SetSessionEmployeesRequest, TodaySessionsResponse,
    UnclosedSessionsResponse,
};
use api::generated::schedule::{ScheduleApi, schedule_routes};
use api::generated::sessions::{SessionsApi, sessions_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::SessionId;
use axum::Router;
use domain::org;
use domain::sessions::{self, NewSession};
use read::schedule::ScheduleQuery;

use crate::groups::check_schedule_period;
use crate::state::AppState;

/// Наименьшее и наибольшее число незакрытых занятий в ответе главной (`limit.coerceIn(1, 50)`).
const UNCLOSED_LIMIT: (i32, i32) = (1, 50);

/// Маршруты занятий, расписания и главной над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    sessions_routes(state.clone(), state.clone())
        .merge(schedule_routes(state.clone(), state.clone()))
        .merge(home_routes(state.clone(), state.clone()))
}

impl SessionsApi for AppState {
    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateSessionRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        let new = NewSession {
            id: body.id,
            group_id: body.group_id,
            date: body.date.0,
            start_time: body.start_time.0,
            end_time: body.end_time.0,
            hall_id: body.hall_id,
            employee_ids: body.employee_ids,
            notes: body.notes,
        };
        let mut tx = self.db.begin().await?;
        sessions::create(&ctx, &mut tx, new).await?;
        let response = read::sessions::session_detail(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: SessionId,
    ) -> Result<SessionDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::sessions::session_detail(&ctx, &mut conn, id).await
    }

    async fn set_employees(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetSessionEmployeesRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        sessions::by_id(&ctx, &mut tx, body.session_id)
            .await?
            .set_employees(&ctx, &mut tx, &body.employee_ids)
            .await?;
        let response = read::sessions::session_detail(&ctx, &mut tx, body.session_id).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn cancel(&self, _: &mut Call, ctx: EmployeeCtx, id: SessionId) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        sessions::by_id(&ctx, &mut tx, id)
            .await?
            .cancel(&ctx, &mut tx, self.clock.now())
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn reschedule(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: SessionId,
        body: RescheduleSessionRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        sessions::by_id(&ctx, &mut tx, id)
            .await?
            .reschedule(
                &ctx,
                &mut tx,
                body.new_date.0,
                body.new_start_time.0,
                body.new_end_time.0,
                body.new_hall_id,
            )
            .await?;
        let response = read::sessions::session_detail(&ctx, &mut tx, id).await?;
        tx.commit().await?;
        Ok(response)
    }
}

impl ScheduleApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ScheduleListRequest,
    ) -> Result<ScheduleListResponse, AppError> {
        check_schedule_period(&ctx, body.from.0, body.to.0)?;
        let query = ScheduleQuery {
            from: body.from.0,
            to: body.to.0,
            hall_ids: body.hall_ids,
            discipline_ids: body.discipline_ids,
            employee_ids: body.employee_ids,
            group_ids: body.group_ids,
        };
        let mut conn = self.db.acquire().await?;
        read::schedule::schedule_list(&ctx, &mut conn, &query).await
    }
}

impl HomeApi for AppState {
    async fn today_sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<TodaySessionsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let today = org::today(&ctx, &mut conn, self.clock.now()).await?;
        read::home::today_sessions(&ctx, &mut conn, today).await
    }

    async fn unclosed_sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        limit: i32,
    ) -> Result<UnclosedSessionsResponse, AppError> {
        let limit = limit.clamp(UNCLOSED_LIMIT.0, UNCLOSED_LIMIT.1);
        let mut conn = self.db.acquire().await?;
        read::home::unclosed_sessions(&ctx, &mut conn, self.clock.now(), limit).await
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::clock::TestClock;
    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use jiff::civil::date;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `SessionsApi`, `ScheduleApi` и `HomeApi` по спеке.
    const OPERATIONS: [(Method, &str); 8] = [
        (Method::POST, "/api/sessions/create"),
        (Method::GET, "/api/sessions/detail"),
        (Method::POST, "/api/sessions/set-employees"),
        (
            Method::POST,
            "/api/sessions/0190a1b2-c3d4-7e5f-8a9b-000000000000/cancel",
        ),
        (
            Method::POST,
            "/api/sessions/0190a1b2-c3d4-7e5f-8a9b-000000000000/reschedule",
        ),
        (Method::POST, "/api/schedule/list"),
        (Method::GET, "/api/home/today-sessions"),
        (Method::GET, "/api/home/unclosed-sessions"),
    ];

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    async fn status(method: Method, path: &str) -> StatusCode {
        let config = Config::from_lookup(|_| None).unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        crate::app(Arc::new(AppState::new(&config, db).unwrap()))
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        for (method, path) in OPERATIONS {
            assert_eq!(
                status(method, path).await,
                StatusCode::UNAUTHORIZED,
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn today_is_org_date_of_clock_moment() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        sqlx::query("UPDATE organizations SET timezone = 'Asia/Vladivostok' WHERE id = $1")
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let config = Config::from_lookup(|_| None).unwrap();
        let clock = Arc::new(TestClock::new());
        // 20:00 UTC 6 декабря — уже 7 декабря во Владивостоке (UTC+10); год в будущем: TestClock не идёт назад
        clock.set("2036-12-06T20:00:00Z".parse().unwrap()).unwrap();
        let state = AppState {
            clock: clock.clone(),
            ..AppState::new(&config, db.pool.clone()).unwrap()
        };
        let today = state
            .today_sessions(&mut call(), ctx.clone())
            .await
            .unwrap();
        assert_eq!(today.date.0, date(2036, 12, 7));

        let error = state
            .list(
                &mut call(),
                ctx,
                ScheduleListRequest {
                    from: date(2026, 12, 7).into(),
                    to: date(2026, 12, 6).into(),
                    discipline_ids: vec![],
                    hall_ids: vec![],
                    employee_ids: vec![],
                    group_ids: vec![],
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "INVALID_SCHEDULE_PERIOD");
    }
}
