//! Создание черновиков и сохранение правок с проверкой ревизии.

use std::collections::HashSet;

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessId, BusinessProcessNodeId, EmployeeId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::NonBlankName;
use athletica_core::{ensure, ensure_some};
use i18n::{Lang, business_processes as messages};
use sqlx::types::Json;
use sqlx::{PgConnection, Postgres, Transaction};

use super::nodes::{DraftNode, EmailRecipient, NotificationRecipient, TaskAssignee};
use super::validation::{MAX_NODES, validate_draft};
use super::{DraftDefinition, EventType, Layout, SchemaVersion};

/// Сохранённая редакция бизнес-процесса.
#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct Draft {
    /// Идентификатор процесса.
    pub id: BusinessProcessId,
    /// Название процесса.
    pub name: String,
    /// Ревизия, которую нужно передать при следующем сохранении.
    #[sqlx(rename = "draft_revision")]
    pub revision: i64,
    /// Редактируемый граф.
    #[sqlx(rename = "draft_definition", json)]
    pub definition: DraftDefinition,
    /// Расположение узлов и камеры.
    #[sqlx(rename = "draft_layout", json)]
    pub layout: Layout,
}

/// Полная замена редактируемой версии процесса.
pub struct SaveDraft {
    /// Идентификатор процесса.
    pub id: BusinessProcessId,
    /// Ревизия, на основе которой внесены правки.
    pub expected_revision: i64,
    /// Название процесса.
    pub name: NonBlankName,
    /// Редактируемый граф с возможными пропусками.
    pub definition: DraftDefinition,
    /// Расположение узлов и камеры.
    pub layout: Layout,
}

/// Проверяет право [ctx] на управление процессами организации.
pub fn require_manage(ctx: &EmployeeCtx) -> Result<(), AppError> {
    ensure!(
        ctx.has_permission(UserPermission::CanManageBusinessProcesses),
        "PERMISSION_DENIED",
        messages::MANAGE_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Создаёт черновик [name] с единственным начальным узлом для [event].
pub async fn create_draft(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    name: NonBlankName,
    event: EventType,
) -> Result<Draft, AppError> {
    require_manage(ctx)?;
    let start = BusinessProcessNodeId::generate();
    let definition = DraftDefinition {
        schema_version: SchemaVersion::V1,
        event_type: event,
        start_node_id: Some(start),
        nodes: vec![DraftNode::Start {
            id: start,
            next: None,
        }],
    };
    insert_draft(
        Actor::Employee(ctx),
        conn,
        name,
        definition,
        Layout::default(),
        None,
    )
    .await
}

/// Записывает новый черновик, при установке шаблона сохраняя его происхождение.
pub(super) async fn insert_draft(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    name: NonBlankName,
    definition: DraftDefinition,
    layout: Layout,
    template: Option<(&str, i32)>,
) -> Result<Draft, AppError> {
    validate_name(&name, actor.lang())?;
    validate_layout(&layout, actor.lang())?;
    let (template_key, template_revision) = template.unzip();
    Ok(sqlx::query_as(
        "INSERT INTO business_processes
             (id, org_id, event_type, name, draft_definition, draft_layout, created_by,
              template_key, template_revision)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING id, name, draft_revision, draft_definition, draft_layout",
    )
    .bind(BusinessProcessId::generate())
    .bind(actor.org_id())
    .bind(event_key(definition.event_type))
    .bind(name.as_str())
    .bind(Json(definition))
    .bind(Json(layout))
    .bind(actor.employee_id())
    .bind(template_key)
    .bind(template_revision)
    .fetch_one(conn)
    .await?)
}

/// Сохраняет [draft] в организации [ctx], удерживая блокировку процесса до фиксации [tx].
pub async fn save_draft(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    draft: SaveDraft,
) -> Result<Draft, AppError> {
    require_manage(ctx)?;
    let current: Option<(String, i64)> = sqlx::query_as(
        "SELECT event_type, draft_revision FROM business_processes
         WHERE id = $1 AND org_id = $2 FOR UPDATE",
    )
    .bind(draft.id)
    .bind(ctx.org_id)
    .fetch_optional(&mut **tx)
    .await?;
    let (event, revision) = ensure_some!(
        current,
        "BUSINESS_PROCESS_NOT_FOUND",
        messages::PROCESS_NOT_FOUND.get(ctx.lang)
    );
    ensure!(
        revision == draft.expected_revision,
        "BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT",
        messages::DRAFT_REVISION_CONFLICT.get(ctx.lang)
    );
    ensure!(
        event == event_key(draft.definition.event_type),
        "BUSINESS_PROCESS_DRAFT_EVENT_MISMATCH",
        messages::DRAFT_EVENT_MISMATCH.get(ctx.lang)
    );

    validate_name(&draft.name, ctx.lang)?;
    validate_draft(&draft.definition, ctx.lang)?;
    validate_layout(&draft.layout, ctx.lang)?;
    validate_employee_references(ctx, tx, &draft.definition, true).await?;

    Ok(sqlx::query_as(
        "UPDATE business_processes
         SET name = $3, draft_definition = $4, draft_layout = $5,
             draft_revision = draft_revision + 1, updated_at = DEFAULT
         WHERE id = $1 AND org_id = $2
         RETURNING id, name, draft_revision, draft_definition, draft_layout",
    )
    .bind(draft.id)
    .bind(ctx.org_id)
    .bind(draft.name.as_str())
    .bind(Json(draft.definition))
    .bind(Json(draft.layout))
    .fetch_one(&mut **tx)
    .await?)
}

/// Ключ события соответствует ключу, используемому опубликованными версиями и назначениями.
pub(super) fn event_key(event: EventType) -> &'static str {
    match event {
        EventType::MembershipExpired => "MembershipExpired",
    }
}

/// Проверяет допустимость названия для записи в PostgreSQL.
fn validate_name(name: &NonBlankName, lang: Lang) -> Result<(), AppError> {
    ensure!(
        !name.as_str().contains('\0'),
        "BUSINESS_PROCESS_NAME_INVALID",
        messages::PROCESS_NAME_INVALID.get(lang)
    );
    Ok(())
}

/// Ограничивает число позиций и проверяет координаты и масштаб.
fn validate_layout(layout: &Layout, lang: Lang) -> Result<(), AppError> {
    ensure!(
        layout.positions.len() <= MAX_NODES,
        "BUSINESS_PROCESS_LAYOUT_LIMIT",
        messages::layout_position_limit(lang, MAX_NODES)
    );
    let positions_valid = layout
        .positions
        .values()
        .all(|p| p.x.is_finite() && p.y.is_finite());
    let viewport_valid = layout
        .viewport
        .is_none_or(|v| v.x.is_finite() && v.y.is_finite() && v.zoom.is_finite());
    ensure!(
        positions_valid && viewport_valid,
        "BUSINESS_PROCESS_DRAFT_LAYOUT_INVALID",
        messages::DRAFT_LAYOUT_INVALID.get(lang)
    );
    Ok(())
}

/// Проверяет заполненные ссылки без требований к доступности сотрудников при исполнении.
/// При сохранении или публикации [lock_employees] удерживает ссылки до фиксации.
async fn validate_employee_references(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    definition: &DraftDefinition,
    lock_employees: bool,
) -> Result<(), AppError> {
    match employee_reference_issues(ctx, conn, definition, lock_employees)
        .await?
        .into_iter()
        .next()
    {
        Some(issue) => Err(issue.into_domain()),
        None => Ok(()),
    }
}

/// Возвращает адрес каждого отсутствующего сотрудника по одной выборке организации.
pub(super) async fn employee_reference_issues(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    definition: &DraftDefinition,
    lock_employees: bool,
) -> Result<Vec<super::validation::Issue>, AppError> {
    let references: Vec<_> = definition
        .nodes
        .iter()
        .filter_map(|node| {
            fixed_employee(node).map(|(employee, field)| (node.id(), employee, field))
        })
        .collect();
    if references.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<_> = references
        .iter()
        .map(|(_, employee, _)| *employee)
        .collect();
    let lock = if lock_employees { " FOR KEY SHARE" } else { "" };
    let employees: HashSet<EmployeeId> = sqlx::query_scalar(&format!(
        "SELECT id FROM employees WHERE org_id = $1 AND id = ANY($2){lock}"
    ))
    .bind(ctx.org_id)
    .bind(ids)
    .fetch_all(conn)
    .await?
    .into_iter()
    .collect();
    Ok(references
        .into_iter()
        .filter(|(_, employee, _)| !employees.contains(employee))
        .map(|(node, _, field)| {
            super::validation::Issue::field(
                node,
                field,
                "BUSINESS_PROCESS_DRAFT_EMPLOYEE_NOT_FOUND",
                &messages::draft_employee_not_found(ctx.lang, field),
                ctx.lang,
            )
        })
        .collect())
}

/// Ссылка на конкретного сотрудника, если её уже заполнили в [node].
fn fixed_employee(node: &DraftNode) -> Option<(EmployeeId, &'static str)> {
    match node {
        DraftNode::TaskCreate {
            assignee:
                Some(TaskAssignee::Employee {
                    employee_id: Some(id),
                }),
            ..
        } => Some((*id, "assignee.employeeId")),
        DraftNode::NotificationSend {
            recipient:
                Some(NotificationRecipient::Employee {
                    employee_id: Some(id),
                }),
            ..
        }
        | DraftNode::EmailSend {
            recipient:
                Some(EmailRecipient::Employee {
                    employee_id: Some(id),
                }),
            ..
        } => Some((*id, "recipient.employeeId")),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
