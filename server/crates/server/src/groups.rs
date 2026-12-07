//! Раздел 4 «Группы и расписание», часть «Группы» — реализация `GroupsApi` (аналог `routes/GroupsRoutes.kt`).
//!
//! Шаблон — раздел 1 (`refdata.rs`): команда открывает транзакцию и вызывает `domain`, чтение — проекцию
//! `read`. «Сегодня» организации — `domain::org::today` по `Clock`, «сейчас» — `self.clock.now()`.

use std::sync::Arc;

use api::generated::groups::{GroupsApi, groups_routes};
use api::generated::models::{
    EditGroupRequest, GroupCreateRequest, GroupDetailResponse, GroupListRequest, GroupListResponse,
    GroupRosterResponse, GroupSelectItem, GroupSessionsResponse, ScheduleSlot,
    SetGroupDisciplinesRequest, SetGroupEmployeesRequest, SetGroupScheduleRequest,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::GroupId;
use athletica_core::time::LocalDate;
use axum::Router;
use domain::groups::{self, Group, NewSlot};
use domain::org;
use i18n::groups::{INVALID_SCHEDULE_PERIOD, schedule_period_too_long};
use jiff::civil::Date;
use read::groups::GroupListQuery;
use sqlx::PgConnection;

use crate::state::AppState;

/// Наибольшая длина периода занятий в днях (`MAX_SCHEDULE_PERIOD_DAYS`).
const MAX_SCHEDULE_PERIOD_DAYS: i32 = 62;

/// Маршруты раздела над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    groups_routes(state.clone(), state.clone())
}

impl GroupsApi for AppState {
    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: GroupCreateRequest,
    ) -> Result<GroupDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let group = Group::create(
            &ctx,
            &mut tx,
            body.id,
            body.name,
            body.discipline_ids,
            &body.employee_ids,
            body.shown_in_widgets,
        )
        .await?;
        let response = self
            .group_detail_response(&ctx, &mut tx, group.id())
            .await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: GroupId,
    ) -> Result<GroupDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        self.group_detail_response(&ctx, &mut conn, id).await
    }

    async fn edit(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: EditGroupRequest,
    ) -> Result<GroupDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let today = self.org_today(&ctx, &mut tx).await?;
        groups::by_id(&ctx, &mut tx, body.id)
            .await?
            .with_new_name(body.name)
            .with_new_disciplines(body.discipline_ids)
            .with_new_employees(body.employee_ids)
            .with_shown_in_widgets(body.shown_in_widgets)
            .save(&ctx, &mut tx, today)
            .await?;
        let response = read::groups::group_detail(&ctx, &mut tx, body.id, today).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: GroupListRequest,
    ) -> Result<GroupListResponse, AppError> {
        let query = GroupListQuery {
            name: body.name,
            discipline_ids: body.discipline_ids,
            employee_ids: body.employee_ids,
        };
        let mut conn = self.db.acquire().await?;
        let today = self.org_today(&ctx, &mut conn).await?;
        read::groups::group_list(&ctx, &mut conn, &query, today).await
    }

    async fn list_for_select(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<Vec<GroupSelectItem>, AppError> {
        let mut conn = self.db.acquire().await?;
        read::groups::group_select(&ctx, &mut conn).await
    }

    async fn roster(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        group_id: GroupId,
    ) -> Result<GroupRosterResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::groups::group_roster(&ctx, &mut conn, group_id, self.clock.now()).await
    }

    async fn sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        group_id: GroupId,
        from: LocalDate,
        to: LocalDate,
    ) -> Result<GroupSessionsResponse, AppError> {
        check_schedule_period(&ctx, from.0, to.0)?;
        let mut conn = self.db.acquire().await?;
        let now = self.clock.now();
        read::groups::group_sessions(&ctx, &mut conn, group_id, from.0, to.0, now).await
    }

    async fn set_disciplines(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetGroupDisciplinesRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = self.org_today(&ctx, &mut tx).await?;
        groups::by_id(&ctx, &mut tx, body.group_id)
            .await?
            .with_new_disciplines(body.discipline_ids)
            .save(&ctx, &mut tx, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn set_employees(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetGroupEmployeesRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = self.org_today(&ctx, &mut tx).await?;
        groups::by_id(&ctx, &mut tx, body.group_id)
            .await?
            .with_new_employees(body.employee_ids)
            .save(&ctx, &mut tx, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn set_schedule(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetGroupScheduleRequest,
    ) -> Result<GroupDetailResponse, AppError> {
        let slots: Vec<NewSlot> = body.slots.iter().map(new_slot).collect();
        let mut tx = self.db.begin().await?;
        let now = self.clock.now();
        let today = org::today(&ctx, &mut tx, now).await?;
        let effective_from = body.effective_from.map(|it| it.0);
        groups::set_schedule(
            &ctx,
            &mut tx,
            body.group_id,
            effective_from,
            &slots,
            today,
            now,
        )
        .await?;
        let response = read::groups::group_detail(&ctx, &mut tx, body.group_id, today).await?;
        tx.commit().await?;
        Ok(response)
    }
}

impl AppState {
    /// «Сегодня» организации [ctx] по бизнес-часам — `OrgCalendar.today()`.
    async fn org_today(
        &self,
        ctx: &EmployeeCtx,
        conn: &mut PgConnection,
    ) -> Result<Date, AppError> {
        org::today(ctx, conn, self.clock.now()).await
    }

    /// Карточка группы [id] с расписанием на сегодня организации.
    async fn group_detail_response(
        &self,
        ctx: &EmployeeCtx,
        conn: &mut PgConnection,
        id: GroupId,
    ) -> Result<GroupDetailResponse, AppError> {
        let today = self.org_today(ctx, conn).await?;
        read::groups::group_detail(ctx, conn, id, today).await
    }
}

/// Правило расписания из слота запроса [slot]; период действия задаёт домен (`toNewSlot`).
fn new_slot(slot: &ScheduleSlot) -> NewSlot {
    NewSlot {
        day_of_week: slot.day_of_week,
        start_at: slot.start_at.0,
        end_at: slot.end_at.0,
        hall_id: slot.hall_id,
    }
}

/// Проверяет период занятий [from]..[to] включительно (`checkSchedulePeriod`): начало не позже окончания
/// (`INVALID_SCHEDULE_PERIOD`) и не больше [`MAX_SCHEDULE_PERIOD_DAYS`] дней (`SCHEDULE_PERIOD_TOO_LONG`).
pub(crate) fn check_schedule_period(
    ctx: &EmployeeCtx,
    from: Date,
    to: Date,
) -> Result<(), AppError> {
    athletica_core::ensure!(
        to >= from,
        "INVALID_SCHEDULE_PERIOD",
        INVALID_SCHEDULE_PERIOD.get(ctx.lang)
    );
    athletica_core::ensure!(
        (to - from).get_days() < MAX_SCHEDULE_PERIOD_DAYS,
        "SCHEDULE_PERIOD_TOO_LONG",
        schedule_period_too_long(ctx.lang, MAX_SCHEDULE_PERIOD_DAYS)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::OrgId;
    use athletica_core::testing::employee_ctx;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use jiff::civil::date;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `GroupsApi` по спеке.
    const OPERATIONS: [(Method, &str); 10] = [
        (Method::POST, "/api/groups/create"),
        (Method::GET, "/api/groups/detail"),
        (Method::POST, "/api/groups/edit"),
        (Method::POST, "/api/groups/list"),
        (Method::GET, "/api/groups/list-for-select"),
        (Method::GET, "/api/groups/roster"),
        (Method::GET, "/api/groups/sessions"),
        (Method::POST, "/api/groups/set-disciplines"),
        (Method::POST, "/api/groups/set-employees"),
        (Method::POST, "/api/groups/set-schedule"),
    ];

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

    #[test]
    fn schedule_period_is_ordered_and_at_most_62_days() {
        let ctx = employee_ctx(OrgId::generate());
        let from = date(2026, 1, 1);
        assert!(check_schedule_period(&ctx, from, from).is_ok());
        assert!(check_schedule_period(&ctx, from, date(2026, 3, 3)).is_ok());
        let long = check_schedule_period(&ctx, from, date(2026, 3, 4)).unwrap_err();
        assert_eq!(
            long.to_string(),
            "SCHEDULE_PERIOD_TOO_LONG: Период расписания не может превышать 62 дней"
        );
        let reversed = check_schedule_period(&ctx, from, date(2025, 12, 31)).unwrap_err();
        assert_eq!(reversed.code(), "INVALID_SCHEDULE_PERIOD");
    }
}
