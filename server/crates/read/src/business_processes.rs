//! Экраны управления процессами и история исполнения по закреплённой версии.

use api::generated::models::{
    BusinessProcessDetailResponse, BusinessProcessListResponse, BusinessProcessRunDetailResponse,
    BusinessProcessRunListItem, BusinessProcessRunListResponse, BusinessProcessRunVersion,
    BusinessProcessStep,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessId, BusinessProcessNodeId, BusinessProcessRunId};
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use athletica_core::{ensure, ensure_some};
use i18n::business_processes::{MANAGE_ACCESS_DENIED, PROCESS_NOT_FOUND, execution_error};
use i18n::notifications::BUSINESS_PROCESS_RUN_NOT_FOUND;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;

const VERSION: &str = "jsonb_build_object(
    'id', v.id, 'versionNumber', v.version_number, 'publishedAt', v.published_at
)";

const PROCESS_JOINS: &str = "LEFT JOIN business_process_bindings b
    ON (b.org_id, b.event_type) = (p.org_id, p.event_type)
LEFT JOIN business_process_versions active
    ON (active.org_id, active.event_type, active.id) = (b.org_id, b.event_type, b.active_version_id)";

fn require_manage(ctx: &EmployeeCtx) -> Result<(), AppError> {
    ensure!(
        ctx.has_permission(UserPermission::CanManageBusinessProcesses),
        "PERMISSION_DENIED",
        MANAGE_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Страница процессов организации с текущим состоянием публикации.
pub async fn list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    limit: i64,
    offset: i64,
) -> Result<BusinessProcessListResponse, AppError> {
    require_manage(ctx)?;
    let items = sqlx::query_scalar::<_, Json<_>>(&format!(
        "SELECT jsonb_build_object(
            'id', p.id, 'name', p.name, 'eventType', p.event_type,
            'latestVersion', CASE WHEN v.id IS NOT NULL THEN {VERSION} END,
            'isActive', COALESCE(active.process_id = p.id, false),
            'hasUnpublishedChanges', p.draft_revision IS DISTINCT FROM p.published_draft_revision
         )
         FROM business_processes p
         {PROCESS_JOINS}
         LEFT JOIN LATERAL (
             SELECT id, version_number, published_at FROM business_process_versions
             WHERE org_id = p.org_id AND process_id = p.id
             ORDER BY version_number DESC LIMIT 1
         ) v ON true
         WHERE p.org_id = $1
         ORDER BY p.created_at DESC, p.id DESC LIMIT $2 OFFSET $3"
    ))
    .bind(ctx.org_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *conn)
    .await?;
    let total = sqlx::query_scalar("SELECT count(*) FROM business_processes WHERE org_id = $1")
        .bind(ctx.org_id)
        .fetch_one(conn)
        .await?;

    Ok(BusinessProcessListResponse {
        items: items.into_iter().map(|Json(item)| item).collect(),
        total,
    })
}

/// Черновик, последняя версия и действующее назначение для события процесса.
pub async fn detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: BusinessProcessId,
) -> Result<BusinessProcessDetailResponse, AppError> {
    require_manage(ctx)?;
    let detail = sqlx::query_scalar::<_, Json<_>>(&format!(
        "SELECT jsonb_build_object(
            'draft', jsonb_build_object(
                'id', p.id, 'name', p.name, 'draftRevision', p.draft_revision,
                'definition', p.draft_definition, 'layout', p.draft_layout
            ),
            'latestVersion', CASE WHEN v.id IS NOT NULL THEN
                {VERSION} || jsonb_build_object('definition', v.definition, 'layout', v.layout) END,
            'hasUnpublishedChanges', p.draft_revision IS DISTINCT FROM p.published_draft_revision,
            'bindingRevision', COALESCE(b.revision, 0),
            'activeVersion', CASE WHEN active.id IS NOT NULL THEN jsonb_build_object(
                'id', active.id, 'versionNumber', active.version_number, 'publishedAt', active.published_at,
                'processId', active.process_id, 'processName', active_process.name
            ) END
         )
         FROM business_processes p
         {PROCESS_JOINS}
         LEFT JOIN business_processes active_process
             ON (active_process.org_id, active_process.id) = (active.org_id, active.process_id)
         LEFT JOIN LATERAL (
             SELECT id, version_number, published_at, definition, layout FROM business_process_versions
             WHERE org_id = p.org_id AND process_id = p.id
             ORDER BY version_number DESC LIMIT 1
         ) v ON true
         WHERE p.org_id = $1 AND p.id = $2"
    ))
    .bind(ctx.org_id)
    .bind(id)
    .fetch_optional(conn)
    .await?;
    let Json(detail) = ensure_some!(
        detail,
        "BUSINESS_PROCESS_NOT_FOUND",
        PROCESS_NOT_FOUND.get(ctx.lang)
    );
    Ok(detail)
}

const RUN_JOINS: &str = "FROM business_process_runs r
JOIN business_process_versions v
    ON (v.org_id, v.process_id, v.id) = (r.org_id, r.process_id, r.version_id)
JOIN business_processes p ON (p.org_id, p.id) = (r.org_id, r.process_id)
JOIN domain_events e ON (e.org_id, e.id) = (r.org_id, r.source_event_id)
LEFT JOIN memberships m
    ON m.org_id = r.org_id AND m.id = CASE
        WHEN e.event_type = 'MembershipExpired' AND pg_input_is_valid(e.payload->>'membershipId', 'uuid')
        THEN (e.payload->>'membershipId')::uuid END
LEFT JOIN clients c ON (c.org_id, c.id) = (m.org_id, m.client_id)";

fn run_item() -> String {
    format!(
        "jsonb_build_object(
            'id', r.id, 'processId', r.process_id, 'processName', p.name, 'eventType', v.event_type,
            'version', {VERSION},
            'source', CASE WHEN c.id IS NOT NULL THEN jsonb_build_object(
                'membershipId', m.id, 'membershipName', m.name, 'clientId', c.id, 'clientName', c.name
            ) END,
            'state', r.state,
            'waitingEmailStatus', CASE WHEN r.state = 'WAITING_EMAIL' THEN (
                SELECT mail.status FROM business_process_steps s
                JOIN org_emails mail ON (mail.org_id, mail.id) = (s.org_id, s.email_id)
                WHERE (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
            ) END,
            'createdAt', r.created_at, 'startedAt', r.started_at, 'finishedAt', r.finished_at
        )"
    )
}

/// Страница запусков организации, при необходимости только по одному процессу.
pub async fn runs_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    process_id: Option<BusinessProcessId>,
    limit: i64,
    offset: i64,
) -> Result<BusinessProcessRunListResponse, AppError> {
    require_manage(ctx)?;
    // Отдельные формы запроса сохраняют прямое условие для обоих индексов истории.
    let filter = if process_id.is_some() {
        " AND r.process_id = $4"
    } else {
        ""
    };
    let sql = format!(
        "SELECT {} {RUN_JOINS}
         WHERE r.org_id = $1{filter}
         ORDER BY r.created_at DESC, r.id DESC LIMIT $2 OFFSET $3",
        run_item()
    );
    let mut query = sqlx::query_scalar::<_, Json<_>>(&sql)
        .bind(ctx.org_id)
        .bind(limit)
        .bind(offset);
    if let Some(process_id) = process_id {
        query = query.bind(process_id);
    }
    let items = query.fetch_all(&mut *conn).await?;
    let total =
        match process_id {
            Some(id) => sqlx::query_scalar(
                "SELECT count(*) FROM business_process_runs WHERE org_id = $1 AND process_id = $2",
            )
            .bind(ctx.org_id)
            .bind(id)
            .fetch_one(conn)
            .await?,
            None => {
                sqlx::query_scalar("SELECT count(*) FROM business_process_runs WHERE org_id = $1")
                    .bind(ctx.org_id)
                    .fetch_one(conn)
                    .await?
            }
        };
    Ok(BusinessProcessRunListResponse {
        items: items.into_iter().map(|Json(item)| item).collect(),
        total,
    })
}

/// История запуска и отдельно декодируемый снимок графа закреплённой версии.
#[derive(sqlx::FromRow)]
struct RunDetailRow {
    /// Метаданные запуска, включая сведения о закреплённой версии.
    #[sqlx(json)]
    run: BusinessProcessRunListItem,
    /// Сохранённое определение графа.
    #[sqlx(json)]
    definition: Value,
    /// Сохранённое расположение узлов.
    #[sqlx(json)]
    layout: Value,
    /// Текущий узел запуска.
    current_node_id: Option<BusinessProcessNodeId>,
    /// Момент следующей попытки для запуска в очереди.
    next_attempt_at: Option<jiff_sqlx::Timestamp>,
    /// История посещённых шагов и их попыток.
    #[sqlx(json)]
    steps: Vec<BusinessProcessStep>,
}

/// Карточка запуска со снимком опубликованной схемы и посещёнными шагами.
pub async fn runs_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: BusinessProcessRunId,
) -> Result<BusinessProcessRunDetailResponse, AppError> {
    require_manage(ctx)?;
    let detail = sqlx::query_as::<_, RunDetailRow>(&format!(
        "SELECT {} AS run, v.definition, v.layout, r.current_node_id,
                CASE WHEN r.state = 'READY' THEN r.next_attempt_at END AS next_attempt_at,
                COALESCE(({STEPS}), '[]'::jsonb) AS steps
         {RUN_JOINS} WHERE r.org_id = $1 AND r.id = $2",
        run_item()
    ))
    .bind(ctx.org_id)
    .bind(id)
    .fetch_optional(conn)
    .await?;
    let mut detail = ensure_some!(
        detail,
        "BUSINESS_PROCESS_RUN_NOT_FOUND",
        BUSINESS_PROCESS_RUN_NOT_FOUND.get(ctx.lang)
    );
    // Неподдерживаемый граф сам может быть причиной отказа, записанного в истории.
    let (definition, layout) = match (
        serde_json::from_value(detail.definition),
        serde_json::from_value(detail.layout),
    ) {
        (Ok(definition), Ok(layout)) => (Some(definition), Some(layout)),
        _ => (None, None),
    };
    for attempt in detail.steps.iter_mut().flat_map(|step| &mut step.attempts) {
        if let Some(error) = &mut attempt.error
            && let Some(message) = execution_error(&error.code)
        {
            error.message = message.get(ctx.lang).to_owned();
        }
    }
    let summary = &detail.run.version;
    Ok(BusinessProcessRunDetailResponse {
        version: BusinessProcessRunVersion {
            id: summary.id,
            version_number: summary.version_number,
            published_at: summary.published_at,
            definition,
            layout,
        },
        run: detail.run,
        current_node_id: detail.current_node_id,
        next_attempt_at: detail.next_attempt_at.map(|at| Instant(at.to_jiff())),
        steps: detail.steps,
    })
}

const STEPS: &str = "SELECT jsonb_agg(jsonb_build_object(
    'id', s.id, 'nodeId', s.node_id, 'state', s.state,
    'startedAt', s.started_at, 'finishedAt', s.finished_at, 'lastFailureId', s.last_failure_id,
    'result', CASE WHEN s.result IS NOT NULL THEN jsonb_build_object(
        'matched', s.result->'matched', 'nextNodeId', s.result->'nextNodeId',
        'membershipId', s.result->'membershipId', 'endDate', s.result->'endDate',
        'taskId', s.result->'taskId', 'notificationId', s.result->'notificationId'
    ) END,
    'email', CASE WHEN mail.id IS NOT NULL THEN jsonb_build_object('id', mail.id, 'status', mail.status) END,
    'attempts', COALESCE((
        SELECT jsonb_agg(jsonb_build_object(
            'attemptNumber', a.attempt_number, 'startedAt', a.started_at, 'finishedAt', a.finished_at,
            'outcome', a.outcome, 'inputValues', a.input_values,
            'error', CASE WHEN a.error_code IS NOT NULL AND a.error_message IS NOT NULL
                THEN jsonb_build_object('code', a.error_code, 'message', a.error_message) END
        ) ORDER BY a.attempt_number)
        FROM business_process_step_attempts a WHERE (a.org_id, a.step_id) = (s.org_id, s.id)
    ), '[]'::jsonb)
) ORDER BY s.started_at, s.id)
FROM business_process_steps s
LEFT JOIN org_emails mail ON (mail.org_id, mail.id) = (s.org_id, s.email_id)
WHERE (s.org_id, s.run_id) = (r.org_id, r.id)";
