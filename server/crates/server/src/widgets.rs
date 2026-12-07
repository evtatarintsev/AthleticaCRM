//! Раздел 4 «Группы и расписание», часть «Виджеты расписания» — реализации `ScheduleWidgetsApi` и
//! `PublicScheduleApi` (аналоги `routes/ScheduleWidgetsRoutes.kt`, `PublicScheduleRoutes.kt`).
//!
//! Команда меняет агрегат `domain::widgets` и в той же транзакции читает карточку `read::widgets`. Публичное
//! расписание — без токена сотрудника, по ключу виджета; «сейчас» — `self.clock.now()`, ответ кэшируется на минуту.

use std::sync::Arc;

use api::generated::models::{
    CreateScheduleWidgetRequest, EditScheduleWidgetRequest, PublicScheduleResponse,
    ScheduleWidgetDetailResponse, ScheduleWidgetIdRequest, ScheduleWidgetListResponse,
};
use api::generated::public_schedule::{PublicScheduleApi, public_schedule_routes};
use api::generated::schedule_widgets::{ScheduleWidgetsApi, schedule_widgets_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ScheduleWidgetId;
use athletica_core::time::LocalDate;
use axum::Router;
use axum::http::{HeaderValue, header};
use domain::widgets::{self, ScheduleWidget, WidgetSettings};
use read::widgets::PublicScheduleQuery;

use crate::lang::lang_from_headers;
use crate::state::AppState;

/// Маршруты виджетов и публичного расписания над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    schedule_widgets_routes(state.clone(), state.clone())
        .merge(public_schedule_routes(state.clone()))
}

impl ScheduleWidgetsApi for AppState {
    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateScheduleWidgetRequest,
    ) -> Result<ScheduleWidgetDetailResponse, AppError> {
        let settings = WidgetSettings {
            enabled: body.enabled,
            horizon: body.horizon,
            show_coaches: body.show_coaches,
            show_hall: body.show_hall,
            show_disciplines: body.show_disciplines,
            excluded_groups: body.excluded_group_ids,
        };
        let mut tx = self.db.begin().await?;
        ScheduleWidget::new(&ctx, body.id, body.name, settings)
            .save(&ctx, &mut tx)
            .await?;
        let response = read::widgets::widget_detail(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ScheduleWidgetIdRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        widgets::by_id(&ctx, &mut tx, body.id)
            .await?
            .delete(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: ScheduleWidgetId,
    ) -> Result<ScheduleWidgetDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::widgets::widget_detail(&ctx, &mut conn, id).await
    }

    async fn edit(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: EditScheduleWidgetRequest,
    ) -> Result<ScheduleWidgetDetailResponse, AppError> {
        let settings = WidgetSettings {
            enabled: body.enabled,
            horizon: body.horizon,
            show_coaches: body.show_coaches,
            show_hall: body.show_hall,
            show_disciplines: body.show_disciplines,
            excluded_groups: body.excluded_group_ids,
        };
        let mut tx = self.db.begin().await?;
        widgets::by_id(&ctx, &mut tx, body.id)
            .await?
            .with(body.name, settings)
            .save(&ctx, &mut tx)
            .await?;
        let response = read::widgets::widget_detail(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<ScheduleWidgetListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::widgets::widget_list(&ctx, &mut conn).await
    }

    async fn regenerate_key(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ScheduleWidgetIdRequest,
    ) -> Result<ScheduleWidgetDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        widgets::by_id(&ctx, &mut tx, body.id)
            .await?
            .regenerate_key(&ctx, &mut tx)
            .await?;
        let response = read::widgets::widget_detail(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        Ok(response)
    }
}

impl PublicScheduleApi for AppState {
    async fn schedule_widget(
        &self,
        call: &mut Call,
        key: String,
        from: Option<LocalDate>,
        to: Option<LocalDate>,
    ) -> Result<PublicScheduleResponse, AppError> {
        let query = PublicScheduleQuery {
            key,
            from: from.map(|date| date.0),
            to: to.map(|date| date.0),
            now: self.clock.now(),
            lang: lang_from_headers(&call.request.headers),
        };
        let mut conn = self.db.acquire().await?;
        let schedule = read::widgets::public_schedule(&mut conn, &query).await?;
        call.response_headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=60"),
        );
        Ok(schedule)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use athletica_core::auth::EmployeePermissions;
    use athletica_core::permissions::UserPermission;
    use athletica_core::testing::TestDb;
    use athletica_core::values::NonBlankName;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use axum::response::Response;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `ScheduleWidgetsApi` по спеке.
    const OPERATIONS: [(Method, &str); 6] = [
        (Method::POST, "/api/schedule-widgets/create"),
        (Method::POST, "/api/schedule-widgets/delete"),
        (Method::GET, "/api/schedule-widgets/detail"),
        (Method::POST, "/api/schedule-widgets/edit"),
        (Method::GET, "/api/schedule-widgets/list"),
        (Method::POST, "/api/schedule-widgets/regenerate-key"),
    ];

    async fn send(state: AppState, method: Method, uri: &str) -> Response {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        crate::app(Arc::new(state)).oneshot(request).await.unwrap()
    }

    fn state(db: sqlx::PgPool) -> AppState {
        AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap()
    }

    fn lazy_state() -> AppState {
        state(
            PgPoolOptions::new()
                .connect_lazy("postgres://localhost/unused")
                .unwrap(),
        )
    }

    async fn body(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        for (method, path) in OPERATIONS {
            let status = send(lazy_state(), method, path).await.status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        }
        let status = send(lazy_state(), Method::GET, "/api/public/schedule-widget")
            .await
            .status();
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn public_schedule_needs_no_token_is_cached_and_hides_unavailable_keys() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.permissions = EmployeePermissions {
            granted: HashSet::from([UserPermission::CanManageWidgets]),
            ..EmployeePermissions::default()
        };
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let mut keys = Vec::new();
        let mut tx = db.pool.begin().await.unwrap();
        for enabled in [true, false] {
            let widget = ScheduleWidget::new(
                &ctx,
                ScheduleWidgetId::generate(),
                NonBlankName::try_from("Сайт".to_owned()).unwrap(),
                WidgetSettings {
                    enabled,
                    ..WidgetSettings::default()
                },
            );
            widget.save(&ctx, &mut tx).await.unwrap();
            keys.push(widget.public_key().to_owned());
        }
        tx.commit().await.unwrap();

        let response = send(
            state(db.pool.clone()),
            Method::GET,
            &format!("/api/public/schedule-widget?key={}", keys[0]),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "public, max-age=60"
        );
        assert!(body(response).await.contains("\"periodStart\""));

        let mut bodies = HashSet::new();
        for key in ["unknown", &keys[1]] {
            let response = send(
                state(db.pool.clone()),
                Method::GET,
                &format!("/api/public/schedule-widget?key={key}"),
            )
            .await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            assert!(!response.headers().contains_key(header::CACHE_CONTROL));
            bodies.insert(body(response).await);
        }
        assert_eq!(bodies.len(), 1);
        assert!(
            bodies
                .iter()
                .all(|body| body.contains("WIDGET_UNAVAILABLE"))
        );
    }
}
