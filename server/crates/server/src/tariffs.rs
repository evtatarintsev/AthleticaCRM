//! Раздел 5 «Финансы», тарифы — реализация `TariffsApi` (аналог `routes/TariffsRoutes.kt`).
//!
//! Команды меняют агрегат `domain::tariffs`, список читает проекция `read::tariffs`. Прав Kotlin не проверяет:
//! достаточно токена сотрудника.

use std::sync::Arc;

use api::generated::models::{
    ArchiveTariffPlanRequest, CreateTariffPlanRequest, TariffPlanListRequest,
    TariffPlanListResponse, UpdateTariffPlanRequest,
};
use api::generated::tariffs::{TariffsApi, tariffs_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use domain::tariffs::{self, TariffPlan};

use crate::state::AppState;

/// Маршруты тарифов над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    tariffs_routes(state.clone(), state.clone())
}

impl TariffsApi for AppState {
    async fn archive(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ArchiveTariffPlanRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let tariff = tariffs::by_id(&ctx, &mut tx, body.id).await?;
        if body.archived {
            tariff.archive(&ctx, &mut tx).await?;
        } else {
            tariff.unarchive(&ctx, &mut tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateTariffPlanRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        TariffPlan::new(
            body.id,
            body.name,
            body.sessions,
            body.duration_value,
            body.duration_unit,
            body.price,
        )
        .save(&ctx, &mut tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TariffPlanListRequest,
    ) -> Result<TariffPlanListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::tariffs::list(&ctx, &mut conn, body.include_archived).await
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateTariffPlanRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        tariffs::by_id(&ctx, &mut tx, body.id)
            .await?
            .with_new(
                body.name,
                body.sessions,
                body.duration_value,
                body.duration_unit,
                body.price,
            )
            .save(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `TariffsApi` по спеке.
    const OPERATIONS: [&str; 4] = [
        "/api/tariffs/archive",
        "/api/tariffs/create",
        "/api/tariffs/list",
        "/api/tariffs/update",
    ];

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let state = Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap());
        for path in OPERATIONS {
            let request = Request::builder()
                .method(Method::POST)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let response = crate::app(state.clone()).oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        }
    }
}
