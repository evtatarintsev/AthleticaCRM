//! Раздел 1 «Справочники» — реализации `BranchesApi`, `HallsApi`, `DisciplinesApi`, `SportCatalogApi`,
//! `LeadSourcesApi`, `AttendanceLabelsApi`, `CustomFieldsApi` (аналоги `routes/BranchesRoutes.kt` и соседей).
//!
//! Реализации — методы [`AppState`], как Kotlin-функции `xxxApi(di.…)`: команда открывает транзакцию и
//! вызывает агрегат `domain`, чтение берёт соединение и вызывает проекцию `read` (design.md, D6, D7).

use std::sync::Arc;

use api::generated::attendance_labels::{AttendanceLabelsApi, attendance_labels_routes};
use api::generated::branches::{BranchesApi, branches_routes};
use api::generated::custom_fields::{CustomFieldsApi, custom_fields_routes};
use api::generated::disciplines::{DisciplinesApi, disciplines_routes};
use api::generated::halls::{HallsApi, halls_routes};
use api::generated::lead_sources::{LeadSourcesApi, lead_sources_routes};
use api::generated::models::{
    AttendanceLabelListResponse, AttendanceLabelRequest, BranchCreateRequest, BranchListResponse,
    BranchUpdateRequest, CreateAttendanceLabelRequest, CreateDisciplineRequest, CreateHallRequest,
    CreateLeadSourceRequest, DeleteBranchRequest, DeleteDisciplineRequest, DeleteHallRequest,
    DeleteLeadSourceRequest, DisciplineListResponse, HallListResponse, LeadSourceListResponse,
    SaveCustomFieldsRequest, SportCatalogResponse, UpdateAttendanceLabelRequest,
    UpdateDisciplineRequest, UpdateHallRequest, UpdateLeadSourceRequest,
};
use api::generated::sport_catalog::{SportCatalogApi, sport_catalog_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::CustomFieldDefinition;
use athletica_core::errors::AppError;
use axum::Router;
use domain::attendance_labels::{self, AttendanceLabel};
use domain::branches::{self, Branch};
use domain::custom_fields;
use domain::disciplines::{self, Discipline};
use domain::halls::{self, Hall};
use domain::lead_sources::{self, LeadSource, LeadSourceDescription};

use crate::state::AppState;

/// Маршруты раздела над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    Router::new()
        .merge(branches_routes(state.clone(), state.clone()))
        .merge(halls_routes(state.clone(), state.clone()))
        .merge(disciplines_routes(state.clone(), state.clone()))
        .merge(sport_catalog_routes(state.clone(), state.clone()))
        .merge(lead_sources_routes(state.clone(), state.clone()))
        .merge(attendance_labels_routes(state.clone(), state.clone()))
        .merge(custom_fields_routes(state.clone(), state.clone()))
}

impl BranchesApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<BranchListResponse, AppError> {
        read::refdata::branches(&ctx, &mut *self.db.acquire().await?).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BranchCreateRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        Branch::new(body.id, body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BranchUpdateRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let branch = branches::by_id(&ctx, &mut tx, body.id).await?;
        branch.renamed(body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteBranchRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for branch in branches::by_ids(&ctx, &mut tx, &body.ids).await? {
            branch.delete(&ctx, &mut tx).await?;
        }
        Ok(tx.commit().await?)
    }
}

impl HallsApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<HallListResponse, AppError> {
        read::refdata::halls(&ctx, &mut *self.db.acquire().await?).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateHallRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        Hall::new(body.id, body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateHallRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let hall = halls::by_id(&ctx, &mut tx, body.id).await?;
        hall.renamed(body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteHallRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for hall in halls::by_ids(&ctx, &mut tx, &body.ids).await? {
            hall.delete(&ctx, &mut tx).await?;
        }
        Ok(tx.commit().await?)
    }
}

impl DisciplinesApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<DisciplineListResponse, AppError> {
        read::refdata::disciplines(&ctx, &mut *self.db.acquire().await?).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateDisciplineRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        Discipline::new(body.id, body.name)
            .save(&ctx, &mut tx)
            .await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateDisciplineRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let discipline = disciplines::by_id(&ctx, &mut tx, body.id).await?;
        discipline.renamed(body.name).save(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteDisciplineRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for discipline in disciplines::by_ids(&ctx, &mut tx, &body.ids).await? {
            discipline.delete(&ctx, &mut tx).await?;
        }
        Ok(tx.commit().await?)
    }
}

impl SportCatalogApi for AppState {
    async fn list(&self, _: &mut Call, _: EmployeeCtx) -> Result<SportCatalogResponse, AppError> {
        Ok(read::sport_catalog::sport_catalog())
    }
}

impl LeadSourcesApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<LeadSourceListResponse, AppError> {
        read::refdata::lead_sources(&ctx, &mut *self.db.acquire().await?).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateLeadSourceRequest,
    ) -> Result<(), AppError> {
        let description = LeadSourceDescription::parse(&body.description, ctx.lang)?;
        let mut tx = self.db.begin().await?;
        LeadSource::new(body.id, body.name, description)
            .save(&ctx, &mut tx)
            .await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateLeadSourceRequest,
    ) -> Result<(), AppError> {
        let description = LeadSourceDescription::parse(&body.description, ctx.lang)?;
        let mut tx = self.db.begin().await?;
        let source = lead_sources::by_id(&ctx, &mut tx, body.id).await?;
        source
            .with(body.name, description)
            .save(&ctx, &mut tx)
            .await?;
        Ok(tx.commit().await?)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteLeadSourceRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for source in lead_sources::by_ids(&ctx, &mut tx, &body.ids).await? {
            source.delete(&ctx, &mut tx).await?;
        }
        Ok(tx.commit().await?)
    }
}

impl AttendanceLabelsApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        include_archived: bool,
    ) -> Result<AttendanceLabelListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::refdata::attendance_labels(&ctx, &mut conn, include_archived).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateAttendanceLabelRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let label = AttendanceLabel::new(&ctx, &mut tx, body.id, &body.name, body.scope).await?;
        label.save(&ctx, &mut tx, self.clock.now()).await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateAttendanceLabelRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let label = attendance_labels::by_id(&ctx, &mut tx, body.id).await?;
        label
            .renamed(&body.name)
            .moved_to(body.position)
            .save(&ctx, &mut tx, self.clock.now())
            .await?;
        Ok(tx.commit().await?)
    }

    async fn archive(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AttendanceLabelRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let label = attendance_labels::by_id(&ctx, &mut tx, body.id).await?;
        label
            .archived()
            .save(&ctx, &mut tx, self.clock.now())
            .await?;
        Ok(tx.commit().await?)
    }

    async fn restore(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AttendanceLabelRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let label = attendance_labels::by_id(&ctx, &mut tx, body.id).await?;
        label
            .restored()
            .save(&ctx, &mut tx, self.clock.now())
            .await?;
        Ok(tx.commit().await?)
    }
}

impl CustomFieldsApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        entity_type: String,
    ) -> Result<Vec<CustomFieldDefinition>, AppError> {
        custom_fields::all(&ctx, &mut *self.db.acquire().await?, &entity_type).await
    }

    async fn save(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SaveCustomFieldsRequest,
    ) -> Result<Vec<CustomFieldDefinition>, AppError> {
        let mut tx = self.db.begin().await?;
        custom_fields::save_all(&ctx, &mut tx, &body.entity_type, &body.fields).await?;
        let saved = custom_fields::all(&ctx, &mut tx, &body.entity_type).await?;
        tx.commit().await?;
        Ok(saved)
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

    /// Все операции раздела по спеке — то, что nginx отправляет на Rust (`location`-ы раздела).
    const OPERATIONS: [(Method, &str); 24] = [
        (Method::GET, "/api/branches/list"),
        (Method::POST, "/api/branches/create"),
        (Method::POST, "/api/branches/update"),
        (Method::POST, "/api/branches/delete"),
        (Method::GET, "/api/halls/list"),
        (Method::POST, "/api/halls/create"),
        (Method::POST, "/api/halls/update"),
        (Method::POST, "/api/halls/delete"),
        (Method::GET, "/api/disciplines/list"),
        (Method::POST, "/api/disciplines/create"),
        (Method::POST, "/api/disciplines/update"),
        (Method::POST, "/api/disciplines/delete"),
        (Method::GET, "/api/sport-catalog/list"),
        (Method::GET, "/api/lead-sources/list"),
        (Method::POST, "/api/lead-sources/create"),
        (Method::POST, "/api/lead-sources/update"),
        (Method::POST, "/api/lead-sources/delete"),
        (Method::GET, "/api/attendance-labels/list"),
        (Method::POST, "/api/attendance-labels/create"),
        (Method::POST, "/api/attendance-labels/update"),
        (Method::POST, "/api/attendance-labels/archive"),
        (Method::POST, "/api/attendance-labels/restore"),
        (Method::GET, "/api/custom-fields/list"),
        (Method::POST, "/api/custom-fields/save"),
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
        assert_eq!(
            status(Method::GET, "/api/branches/other").await,
            StatusCode::NOT_FOUND
        );
    }
}
