//! Публикация неизменяемого графа и управление активным назначением.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessId, BusinessProcessVersionId};
use athletica_core::{ensure, ensure_some};
use i18n::{Lang, business_processes as messages};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};

use super::bindings::lock_for_change;
use super::drafts::{event_key, require_manage, validate_employee_references};
use super::validation::validate_for_execution;
use super::{DraftDefinition, Layout};
use crate::audit::{self, AuditAction};

const AUDIT_ENTITY: &str = "business_process";

/// Новая версия и ревизии для следующих команд управления.
#[derive(Debug)]
pub struct Publication {
    /// Идентификатор опубликованной версии.
    pub version_id: BusinessProcessVersionId,
    /// Порядковый номер версии внутри процесса.
    pub version_number: i32,
    /// Ревизия черновика после публикации.
    pub draft_revision: i64,
    /// Ревизия назначения после включения.
    pub binding_revision: i64,
}

/// Публикует черновик [id] как новую активную версию при совпадении обеих ожидаемых ревизий.
pub async fn publish(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    id: BusinessProcessId,
    expected_draft_revision: i64,
    expected_binding_revision: i64,
    now: Timestamp,
) -> Result<Publication, AppError> {
    require_manage(ctx)?;
    let draft: Option<(String, i64, Json<DraftDefinition>, Json<Layout>)> = sqlx::query_as(
        "SELECT event_type, draft_revision, draft_definition, draft_layout
         FROM business_processes WHERE org_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.org_id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let (event, revision, Json(draft), layout) = ensure_some!(
        draft,
        "BUSINESS_PROCESS_NOT_FOUND",
        messages::PROCESS_NOT_FOUND.get(ctx.lang)
    );
    ensure!(
        revision == expected_draft_revision,
        "BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT",
        messages::DRAFT_REVISION_CONFLICT.get(ctx.lang)
    );
    let (previous_version, binding_revision) = lock_for_change(tx, ctx.org_id, &event).await?;
    require_binding_revision(ctx.lang, binding_revision, expected_binding_revision)?;

    ensure!(
        event == event_key(draft.event_type),
        "BUSINESS_PROCESS_DRAFT_EVENT_MISMATCH",
        messages::DRAFT_EVENT_MISMATCH.get(ctx.lang)
    );
    let definition = validate_for_execution(&draft, ctx.lang)?;
    validate_employee_references(ctx, tx, &draft, true).await?;

    let version_id = BusinessProcessVersionId::generate();
    let version_number = sqlx::query_scalar(
        "INSERT INTO business_process_versions
            (id, org_id, process_id, event_type, version_number, start_node_id,
             definition, layout, published_by, published_at)
         VALUES ($1, $2, $3, $4,
             (SELECT COALESCE(MAX(version_number), 0) + 1
              FROM business_process_versions WHERE org_id = $2 AND process_id = $3),
             $5, $6, $7, $8, $9)
         RETURNING version_number",
    )
    .bind(version_id)
    .bind(ctx.org_id)
    .bind(id)
    .bind(&event)
    .bind(definition.start_node_id)
    .bind(Json(definition))
    .bind(layout)
    .bind(ctx.employee.id)
    .bind(now.to_sqlx())
    .fetch_one(&mut **tx)
    .await?;

    let draft_revision = sqlx::query_scalar(
        "UPDATE business_processes
         SET draft_revision = draft_revision + 1,
             published_draft_revision = draft_revision + 1, updated_at = DEFAULT
         WHERE org_id = $1 AND id = $2 RETURNING draft_revision",
    )
    .bind(ctx.org_id)
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let binding_revision = set_active_version(ctx, tx, &event, Some(version_id)).await?;
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        AUDIT_ENTITY,
        id,
        Some(json!({
            "eventType": event,
            "previousVersionId": previous_version,
            "activeVersionId": version_id,
            "versionNumber": version_number,
            "draftRevision": draft_revision,
            "bindingRevision": binding_revision,
        })),
    )
    .await?;

    Ok(Publication {
        version_id,
        version_number,
        draft_revision,
        binding_revision,
    })
}

/// Отключает активный процесс [id] при совпадении ревизии и возвращает новую ревизию назначения.
pub async fn disable(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    id: BusinessProcessId,
    expected_binding_revision: i64,
) -> Result<i64, AppError> {
    require_manage(ctx)?;
    let event: Option<String> = sqlx::query_scalar(
        "SELECT event_type FROM business_processes WHERE org_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.org_id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let event = ensure_some!(
        event,
        "BUSINESS_PROCESS_NOT_FOUND",
        messages::PROCESS_NOT_FOUND.get(ctx.lang)
    );
    let (previous_version, revision) = lock_for_change(tx, ctx.org_id, &event).await?;
    require_binding_revision(ctx.lang, revision, expected_binding_revision)?;
    let is_active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM business_process_versions
         WHERE org_id = $1 AND process_id = $2 AND id = $3)",
    )
    .bind(ctx.org_id)
    .bind(id)
    .bind(previous_version)
    .fetch_one(&mut **tx)
    .await?;
    ensure!(
        is_active,
        "BUSINESS_PROCESS_NOT_ACTIVE",
        messages::PROCESS_NOT_ACTIVE.get(ctx.lang)
    );

    let revision = set_active_version(ctx, tx, &event, None).await?;
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        AUDIT_ENTITY,
        id,
        Some(json!({
            "eventType": event,
            "previousVersionId": previous_version,
            "activeVersionId": null,
            "bindingRevision": revision,
        })),
    )
    .await?;
    Ok(revision)
}

/// Отклоняет запрос, сделанный по устаревшему назначению.
fn require_binding_revision(lang: Lang, revision: i64, expected: i64) -> Result<(), AppError> {
    ensure!(
        revision == expected,
        "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT",
        messages::BINDING_REVISION_CONFLICT.get(lang)
    );
    Ok(())
}

/// Переключает версию под уже полученной исключительной блокировкой назначения.
async fn set_active_version(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    event: &str,
    version_id: Option<BusinessProcessVersionId>,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(
        "UPDATE business_process_bindings SET active_version_id = $3, revision = revision + 1
         WHERE org_id = $1 AND event_type = $2 RETURNING revision",
    )
    .bind(ctx.org_id)
    .bind(event)
    .bind(version_id)
    .fetch_one(&mut **tx)
    .await?)
}

#[cfg(test)]
mod tests;
