//! Задачи сотрудников — аналог `domain/tasks` (`Tasks`, `DbTasks`, `DbTask`, `TaskState`).
//!
//! Агрегат неизменяемый: команды возвращают копию, [`Task::save`] пишет её в той же транзакции. Без права
//! `CAN_MANAGE_TASKS` сотрудник меняет только свои задачи (автор или исполнитель); неназначенную чужую задачу
//! он может только взять себе. Аудита и доменных событий у задач нет, как в Kotlin. Видимость на чтение
//! (`CAN_VIEW_ALL_TASKS`) — в проекциях `read::tasks`.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::{TaskStatus, db_code, from_db_code};
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientId, EmployeeId, OrgId, TaskId, UploadId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::NonBlankName;
use i18n::business_processes::EMPLOYEE_RECIPIENT_UNAVAILABLE;
use i18n::clients::CLIENT_NOT_FOUND;
use i18n::org::ORG_NOT_FOUND;
use i18n::tasks::{
    TASK_ALREADY_EXISTS, TASK_CLIENT_NOT_FOUND, TASK_DUE_DATE_OUT_OF_RANGE, TASK_NOT_FOUND,
    TASK_UPLOAD_NOT_FOUND, task_already_assigned, task_permission_denied,
};
use jiff::{Span, Timestamp, tz::TimeZone};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::{employees, uploads};

/// Состояние задачи; момент завершения есть только у завершённой.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Создана, ещё не взята в работу.
    Pending,
    /// Выполняется.
    InProgress,
    /// Приостановлена.
    Paused,
    /// Завершена в момент.
    Completed(Timestamp),
}

/// Незавершённое состояние, в которое задачу переводит [`Task::move_to`] (`TaskState.Open`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenState {
    /// Создана, ещё не взята в работу.
    Pending,
    /// Выполняется.
    InProgress,
    /// Приостановлена.
    Paused,
}

impl TaskState {
    /// Статус для хранения и API.
    pub fn status(self) -> TaskStatus {
        match self {
            Self::Pending => TaskStatus::Pending,
            Self::InProgress => TaskStatus::InProgress,
            Self::Paused => TaskStatus::Paused,
            Self::Completed(_) => TaskStatus::Completed,
        }
    }
}

/// Редактируемые поля задачи — при создании и в [`Task::with_new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFields {
    /// Заголовок.
    pub title: NonBlankName,
    /// Описание.
    pub description: String,
    /// Привязанный клиент.
    pub client_id: Option<ClientId>,
    /// Начало срока выполнения.
    pub due_date: Option<Timestamp>,
    /// Конец срока выполнения.
    pub due_date_end: Option<Timestamp>,
}

/// Данные новой системной задачи, связанной с клиентом.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemTaskFields {
    /// Заголовок.
    pub title: NonBlankName,
    /// Описание.
    pub description: String,
    /// Клиент организации.
    pub client_id: ClientId,
    /// Выбранный исполнитель; `None` оставляет задачу свободной.
    pub assignee_id: Option<EmployeeId>,
    /// Срок в календарных днях от создания в часовом поясе организации.
    pub due_in_days: Option<u32>,
}

/// Задача организации.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Идентификатор.
    id: TaskId,
    /// Организация-владелец.
    org_id: OrgId,
    /// Автор; `None` — задачу создала система.
    created_by: Option<EmployeeId>,
    /// Исполнитель.
    assignee_id: Option<EmployeeId>,
    /// Привязанный клиент.
    client_id: Option<ClientId>,
    /// Заголовок.
    title: String,
    /// Описание.
    description: String,
    /// Состояние.
    state: TaskState,
    /// Начало срока выполнения.
    due_date: Option<Timestamp>,
    /// Конец срока выполнения.
    due_date_end: Option<Timestamp>,
    /// Вложения.
    attachments: Vec<UploadId>,
    /// Вложения на момент загрузки из БД; [`Task::save`] пишет только разницу с ними.
    persisted_attachments: Vec<UploadId>,
    /// Сохранение этой копии захватывает неназначенную задачу.
    claiming_unassigned: bool,
}

impl Task {
    /// Идентификатор.
    pub fn id(&self) -> TaskId {
        self.id
    }

    /// Автор; `None` — система.
    pub fn created_by(&self) -> Option<EmployeeId> {
        self.created_by
    }

    /// Исполнитель.
    pub fn assignee_id(&self) -> Option<EmployeeId> {
        self.assignee_id
    }

    /// Привязанный клиент.
    pub fn client_id(&self) -> Option<ClientId> {
        self.client_id
    }

    /// Состояние.
    pub fn state(&self) -> TaskState {
        self.state
    }

    /// Вложения.
    pub fn attachments(&self) -> &[UploadId] {
        &self.attachments
    }

    /// Копия с полями [fields] (`withNew`); нужны права на редактирование.
    pub fn with_new(self, ctx: &EmployeeCtx, fields: TaskFields) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        Ok(Self {
            title: fields.title.into(),
            description: fields.description,
            client_id: fields.client_id,
            due_date: fields.due_date,
            due_date_end: fields.due_date_end,
            ..self
        })
    }

    /// Копия с исполнителем [employee] сотрудника организации (`assignTo`). Без прав на редактирование можно
    /// только взять себе задачу без исполнителя; сохранение такой копии не перезапишет исполнителя, которого
    /// успели назначить параллельно.
    pub fn assign_to(self, ctx: &EmployeeCtx, employee: EmployeeId) -> Result<Self, AppError> {
        let takes_for_self = self.assignee_id.is_none() && employee == ctx.employee.id;
        if !takes_for_self {
            self.require_editable(ctx)?;
        }
        Ok(Self {
            assignee_id: Some(employee),
            claiming_unassigned: takes_for_self,
            ..self
        })
    }

    /// Копия без исполнителя (`unassign`); нужны права на редактирование.
    pub fn unassign(self, ctx: &EmployeeCtx) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        Ok(Self {
            assignee_id: None,
            ..self
        })
    }

    /// Завершённая в момент [now] копия (`complete`); уже завершённая не меняется. Нужны права на
    /// редактирование.
    pub fn complete(self, ctx: &EmployeeCtx, now: Timestamp) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        if matches!(self.state, TaskState::Completed(_)) {
            return Ok(self);
        }
        Ok(Self {
            state: TaskState::Completed(now),
            ..self
        })
    }

    /// Копия в незавершённом состоянии [to] (`moveTo`); у завершённой — переоткрытие со сбросом момента
    /// завершения. Нужны права на редактирование.
    pub fn move_to(self, ctx: &EmployeeCtx, to: OpenState) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        let state = match to {
            OpenState::Pending => TaskState::Pending,
            OpenState::InProgress => TaskState::InProgress,
            OpenState::Paused => TaskState::Paused,
        };
        Ok(Self { state, ..self })
    }

    /// Копия с вложением [upload] (`attach`); уже прикреплённое не дублируется. Нужны права на редактирование.
    pub fn attach(mut self, ctx: &EmployeeCtx, upload: UploadId) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        if !self.attachments.contains(&upload) {
            self.attachments.push(upload);
        }
        Ok(self)
    }

    /// Копия без вложения [upload] (`detach`); нужны права на редактирование.
    pub fn detach(mut self, ctx: &EmployeeCtx, upload: UploadId) -> Result<Self, AppError> {
        self.require_editable(ctx)?;
        self.attachments.retain(|it| *it != upload);
        Ok(self)
    }

    /// Сохраняет задачу, `updated_at` — [now] (`DbTask.save`). Клиент не из организации задачи —
    /// `CLIENT_NOT_FOUND`, новый файл не из неё — `UPLOAD_NOT_FOUND`; вложения пишутся разницей с загруженными,
    /// поэтому связки параллельных транзакций не теряются. Захват неназначенной задачи, которую успели
    /// назначить, — `TASK_ALREADY_ASSIGNED`.
    pub async fn save(&self, tx: &mut PgConnection, now: Timestamp) -> Result<(), AppError> {
        if let Some(client_id) = self.client_id {
            athletica_core::ensure!(
                client_in_org(tx, self.org_id, client_id).await?,
                "CLIENT_NOT_FOUND",
                TASK_CLIENT_NOT_FOUND.ru
            );
        }
        let completed_at = match self.state {
            TaskState::Completed(at) => Some(at.to_sqlx()),
            _ => None,
        };
        let updated = sqlx::query(
            "UPDATE tasks
             SET assignee_id = $1, client_id = $2, title = $3, description = $4, status = $5, due_date = $6,
                 due_date_end = $7, completed_at = $8, updated_at = $9
             WHERE id = $10 AND org_id = $11
               AND (NOT $12 OR assignee_id IS NULL)",
        )
        .bind(self.assignee_id)
        .bind(self.client_id)
        .bind(&self.title)
        .bind(&self.description)
        .bind(db_code(self.state.status()))
        .bind(self.due_date.map(|it| it.to_sqlx()))
        .bind(self.due_date_end.map(|it| it.to_sqlx()))
        .bind(completed_at)
        .bind(now.to_sqlx())
        .bind(self.id)
        .bind(self.org_id)
        .bind(self.claiming_unassigned)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(
            !self.claiming_unassigned || updated == 1,
            "TASK_ALREADY_ASSIGNED",
            task_already_assigned(self.id)
        );

        let removed: Vec<UploadId> = self
            .persisted_attachments
            .iter()
            .filter(|it| !self.attachments.contains(it))
            .copied()
            .collect();
        if !removed.is_empty() {
            sqlx::query("DELETE FROM task_attachments WHERE task_id = $1 AND upload_id = ANY($2)")
                .bind(self.id)
                .bind(removed)
                .execute(&mut *tx)
                .await?;
        }
        for upload in self
            .attachments
            .iter()
            .filter(|it| !self.persisted_attachments.contains(it))
        {
            athletica_core::ensure!(
                uploads::in_org(tx, self.org_id, *upload).await?,
                "UPLOAD_NOT_FOUND",
                TASK_UPLOAD_NOT_FOUND.ru
            );
            sqlx::query(
                "INSERT INTO task_attachments (task_id, upload_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(self.id)
            .bind(upload)
            .execute(&mut *tx)
            .await
            .on_violation("task_attachments_upload_id_fkey", || {
                AppError::domain("UPLOAD_NOT_FOUND", TASK_UPLOAD_NOT_FOUND.ru)
            })?;
        }
        Ok(())
    }

    /// Права на редактирование: `CAN_MANAGE_TASKS`, автор или исполнитель, иначе `PERMISSION_DENIED`
    /// (`requireEditable`).
    fn require_editable(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        let me = Some(ctx.employee.id);
        athletica_core::ensure!(
            ctx.has_permission(UserPermission::CanManageTasks)
                || self.created_by == me
                || self.assignee_id == me,
            "PERMISSION_DENIED",
            task_permission_denied(self.id)
        );
        Ok(())
    }
}

/// Есть ли клиент [id] в организации [org_id] (`clientInOrg`): внешний ключ организацию не видит.
async fn client_in_org(
    tx: &mut PgConnection,
    org_id: OrgId,
    id: ClientId,
) -> Result<bool, AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM clients WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(org_id)
            .fetch_optional(tx)
            .await?;
    Ok(found.is_some())
}

/// Создаёт задачу [id] со статусом «новая» без исполнителя и вложений в момент [now] (`Tasks.new`); автор —
/// сотрудник [actor], у системы — нет автора. Клиент не из организации — `CLIENT_NOT_FOUND`, занятый
/// идентификатор — `TASK_ALREADY_EXISTS`.
pub async fn create(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: TaskId,
    fields: TaskFields,
    now: Timestamp,
) -> Result<Task, AppError> {
    insert(actor, tx, id, fields, None, now).await
}

/// Создаёт для системы [actor] задачу [id] с клиентом из [fields]. Назначенный сотрудник
/// должен иметь действующий доступ в той же организации. Вызывать в транзакции [tx],
/// которая удерживает блокировку сотрудника до фиксации задачи.
pub async fn create_by_system(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: TaskId,
    fields: SystemTaskFields,
    now: Timestamp,
) -> Result<Task, AppError> {
    athletica_core::ensure!(
        matches!(actor, Actor::System(_)),
        "PERMISSION_DENIED",
        "Системную задачу может создать только система"
    );
    if let Some(assignee_id) = fields.assignee_id {
        athletica_core::ensure!(
            employees::lock_active(actor, tx, assignee_id).await?,
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE",
            EMPLOYEE_RECIPIENT_UNAVAILABLE.get(actor.lang())
        );
    }
    let due_date = system_task_due_date(actor, tx, now, fields.due_in_days).await?;
    let task_fields = TaskFields {
        title: fields.title,
        description: fields.description,
        client_id: Some(fields.client_id),
        due_date,
        due_date_end: None,
    };
    insert(actor, tx, id, task_fields, fields.assignee_id, now).await
}

/// Вычисляет срок системной задачи по правилам календаря организации.
pub(crate) async fn system_task_due_date(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    now: Timestamp,
    due_in_days: Option<u32>,
) -> Result<Option<Timestamp>, AppError> {
    match due_in_days {
        None => Ok(None),
        Some(0) => Ok(Some(now)),
        Some(days) => Ok(Some(calendar_due_date(actor, conn, now, days).await?)),
    }
}

/// Прибавляет [days] календарных дней к местному времени [now] организации [actor].
async fn calendar_due_date(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    now: Timestamp,
    days: u32,
) -> Result<Timestamp, AppError> {
    let timezone: Option<String> =
        sqlx::query_scalar("SELECT timezone FROM organizations WHERE id = $1")
            .bind(actor.org_id())
            .fetch_optional(tx)
            .await?;
    let timezone =
        athletica_core::ensure_some!(timezone, "ORG_NOT_FOUND", ORG_NOT_FOUND.get(actor.lang()));
    let timezone = TimeZone::get(&timezone).map_err(|error| AppError::Internal(error.into()))?;
    Span::new()
        .try_days(days)
        .and_then(|span| now.to_zoned(timezone).checked_add(span))
        .map(|due| due.timestamp())
        .map_err(|_| {
            AppError::domain(
                "TASK_DUE_DATE_OUT_OF_RANGE",
                TASK_DUE_DATE_OUT_OF_RANGE.get(actor.lang()),
            )
        })
}

/// Записывает новую задачу с выбранным автором и уже проверенным исполнителем.
async fn insert(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: TaskId,
    fields: TaskFields,
    assignee_id: Option<EmployeeId>,
    now: Timestamp,
) -> Result<Task, AppError> {
    let org_id = actor.org_id();
    if let Some(client_id) = fields.client_id {
        athletica_core::ensure!(
            client_in_org(tx, org_id, client_id).await?,
            "CLIENT_NOT_FOUND",
            CLIENT_NOT_FOUND.get(actor.lang())
        );
    }
    let created_by = actor.employee_id();
    sqlx::query(
        "INSERT INTO tasks (id, org_id, created_by, assignee_id, client_id, title, description,
                            status, due_date, due_date_end, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'PENDING', $8, $9, $10, $10)",
    )
    .bind(id)
    .bind(org_id)
    .bind(created_by)
    .bind(assignee_id)
    .bind(fields.client_id)
    .bind(fields.title.as_str())
    .bind(&fields.description)
    .bind(fields.due_date.map(|it| it.to_sqlx()))
    .bind(fields.due_date_end.map(|it| it.to_sqlx()))
    .bind(now.to_sqlx())
    .execute(tx)
    .await
    .on_violation("tasks_pkey", || {
        AppError::domain("TASK_ALREADY_EXISTS", TASK_ALREADY_EXISTS.ru)
    })?;
    Ok(Task {
        id,
        org_id,
        created_by,
        assignee_id,
        client_id: fields.client_id,
        title: fields.title.into(),
        description: fields.description,
        state: TaskState::Pending,
        due_date: fields.due_date,
        due_date_end: fields.due_date_end,
        attachments: Vec::new(),
        persisted_attachments: Vec::new(),
        claiming_unassigned: false,
    })
}

/// Строка задачи с вложениями.
#[derive(sqlx::FromRow)]
struct TaskRow {
    /// Идентификатор.
    id: TaskId,
    /// Автор.
    created_by: Option<EmployeeId>,
    /// Исполнитель.
    assignee_id: Option<EmployeeId>,
    /// Клиент.
    client_id: Option<ClientId>,
    /// Заголовок.
    title: String,
    /// Описание.
    description: String,
    /// Статус — имя константы Kotlin.
    status: String,
    /// Начало срока.
    due_date: Option<jiff_sqlx::Timestamp>,
    /// Конец срока.
    due_date_end: Option<jiff_sqlx::Timestamp>,
    /// Момент завершения.
    completed_at: Option<jiff_sqlx::Timestamp>,
    /// Вложения.
    attachments: Vec<UploadId>,
}

impl TaskRow {
    /// Задача организации [org_id] из строки.
    fn into_task(self, org_id: OrgId) -> Result<Task, AppError> {
        let state = match from_db_code(&self.status)? {
            TaskStatus::Pending => TaskState::Pending,
            TaskStatus::InProgress => TaskState::InProgress,
            TaskStatus::Paused => TaskState::Paused,
            TaskStatus::Completed => TaskState::Completed(
                self.completed_at
                    .ok_or_else(|| {
                        AppError::Internal(anyhow::anyhow!(
                            "Завершённая задача {} без момента завершения",
                            self.id
                        ))
                    })?
                    .to_jiff(),
            ),
        };
        Ok(Task {
            id: self.id,
            org_id,
            created_by: self.created_by,
            assignee_id: self.assignee_id,
            client_id: self.client_id,
            title: self.title,
            description: self.description,
            state,
            due_date: self.due_date.map(|it| it.to_jiff()),
            due_date_end: self.due_date_end.map(|it| it.to_jiff()),
            persisted_attachments: self.attachments.clone(),
            attachments: self.attachments,
            claiming_unassigned: false,
        })
    }
}

/// Задачи [ids] организации [ctx] в порядке [ids] (`byIds`); хотя бы одной нет — `TASK_NOT_FOUND`.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[TaskId],
) -> Result<Vec<Task>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<TaskRow> = sqlx::query_as(
        "SELECT t.id, t.created_by, t.assignee_id, t.client_id, t.title, t.description, t.status,
                t.due_date, t.due_date_end, t.completed_at,
                ARRAY(SELECT ta.upload_id FROM task_attachments ta WHERE ta.task_id = t.id) AS attachments
         FROM tasks t
         WHERE t.id = ANY($1) AND t.org_id = $2",
    )
    .bind(ids)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    let tasks = rows
        .into_iter()
        .map(|row| row.into_task(ctx.org_id))
        .collect::<Result<Vec<_>, _>>()?;
    ids.iter()
        .map(|id| {
            tasks
                .iter()
                .find(|task| task.id == *id)
                .cloned()
                .ok_or_else(|| AppError::domain("TASK_NOT_FOUND", TASK_NOT_FOUND.ru))
        })
        .collect()
}

/// Задача [id] организации [ctx] (`byId`); нет — `TASK_NOT_FOUND`.
pub async fn by_id(ctx: &EmployeeCtx, tx: &mut PgConnection, id: TaskId) -> Result<Task, AppError> {
    let mut tasks = by_ids(ctx, tx, &[id]).await?;
    Ok(tasks.remove(0))
}

/// Завершает задачу [id] организации [org_id] в момент [now] от имени системы, без проверки прав
/// (`completeBySystem`): так система закрывает свои задачи. Завершённая или удалённая не меняется.
pub async fn complete_by_system(
    tx: &mut PgConnection,
    org_id: OrgId,
    id: TaskId,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE tasks SET status = 'COMPLETED', completed_at = $1, updated_at = $1
         WHERE id = $2 AND org_id = $3 AND status <> 'COMPLETED'",
    )
    .bind(now.to_sqlx())
    .bind(id)
    .bind(org_id)
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;
    use std::time::Duration;

    use athletica_core::auth::{EmployeePermissions, SystemCtx};
    use athletica_core::ids::UserId;
    use athletica_core::lang::Lang;
    use athletica_core::money::Currency;
    use athletica_core::testing::{TestDb, employee_ctx};
    use tokio::sync::Barrier;

    use super::*;
    use crate::business_processes::context::MembershipContext;
    use crate::business_processes::nodes::{TaskAssignee, TextFragment};
    use crate::business_processes::preparation::prepare_task;
    use crate::testing::{Issue, MembershipFixture};

    const NOW: Timestamp = Timestamp::constant(1_790_000_000, 0);

    /// Автор задач, коллега без прав и руководитель с `CAN_MANAGE_TASKS` одной организации.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        other: EmployeeCtx,
        manager: EmployeeCtx,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            db.insert_employee(&ctx).await.unwrap();
            let other = colleague(&db, ctx.org_id, HashSet::new()).await;
            let manager = colleague(
                &db,
                ctx.org_id,
                HashSet::from([UserPermission::CanManageTasks]),
            )
            .await;
            Self {
                db,
                ctx,
                other,
                manager,
            }
        }

        async fn task(&self, ctx: &EmployeeCtx) -> TaskId {
            let id = TaskId::generate();
            let mut tx = self.db.pool.begin().await.unwrap();
            create(Actor::Employee(ctx), &mut tx, id, fields(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            id
        }

        async fn system_task(&self) -> TaskId {
            let system = SystemCtx {
                org_id: self.ctx.org_id,
                currency: Currency::Rub,
            };
            let id = TaskId::generate();
            let mut tx = self.db.pool.begin().await.unwrap();
            create(Actor::System(&system), &mut tx, id, fields(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            id
        }

        /// Команда [command] над задачей [id] от имени [ctx] с сохранением в момент [now].
        async fn change(
            &self,
            ctx: &EmployeeCtx,
            id: TaskId,
            now: Timestamp,
            command: impl FnOnce(Task) -> Result<Task, AppError>,
        ) -> Result<(), AppError> {
            let mut tx = self.db.pool.begin().await.unwrap();
            command(by_id(ctx, &mut tx, id).await?)?
                .save(&mut tx, now)
                .await?;
            tx.commit().await.unwrap();
            Ok(())
        }

        async fn loaded(&self, id: TaskId) -> Task {
            let mut conn = self.db.pool.acquire().await.unwrap();
            by_id(&self.ctx, &mut conn, id).await.unwrap()
        }

        async fn upload(&self, ctx: &EmployeeCtx) -> UploadId {
            let id = UploadId::generate();
            sqlx::query(
                "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
                 VALUES ($1, $2, $3, 'k', 'a.pdf', 'application/pdf', 1)",
            )
            .bind(id)
            .bind(ctx.org_id)
            .bind(ctx.user_id)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn client(&self, org_id: OrgId) -> ClientId {
            let id = ClientId::generate();
            sqlx::query(
                "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Анна', 'FEMALE')",
            )
            .bind(id)
            .bind(org_id)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn count(&self, sql: &str) -> i64 {
            sqlx::query_scalar(sql)
                .fetch_one(&self.db.pool)
                .await
                .unwrap()
        }
    }

    /// Сотрудник организации [org_id] с логином и правами [granted].
    async fn colleague(
        db: &TestDb,
        org_id: OrgId,
        granted: HashSet<UserPermission>,
    ) -> EmployeeCtx {
        let mut ctx = EmployeeCtx {
            user_id: UserId::generate(),
            ..employee_ctx(org_id)
        };
        ctx.employee.permissions = EmployeePermissions {
            granted,
            ..EmployeePermissions::default()
        };
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(ctx.user_id)
            .bind(ctx.user_id.to_string())
            .execute(&db.pool)
            .await
            .unwrap();
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    fn fields(client_id: Option<ClientId>) -> TaskFields {
        TaskFields {
            title: NonBlankName::try_from("Позвонить".to_owned()).unwrap(),
            description: "Описание".into(),
            client_id,
            due_date: None,
            due_date_end: None,
        }
    }

    fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[tokio::test]
    async fn system_task_uses_selected_assignee_and_calendar_deadline() -> anyhow::Result<()> {
        let f = MembershipFixture::new().await?;
        let client_id = f.client().await?;
        let membership_id = f.issue(client_id, Issue::default()).await?.terms().id;
        let selected = colleague(&f.db, f.ctx.org_id, HashSet::new()).await;
        sqlx::query("UPDATE organizations SET timezone = 'Europe/Berlin' WHERE id = $1")
            .bind(f.ctx.org_id)
            .execute(&f.db.pool)
            .await?;
        let now: Timestamp = "2026-03-28T11:00:00Z".parse()?;
        let tomorrow: Timestamp = "2026-03-29T10:00:00Z".parse()?;
        let actor = Actor::System(&f.system);
        let mut tx = f.db.pool.begin().await?;
        let context = MembershipContext::load(
            actor,
            &mut tx,
            membership_id,
            jiff::civil::date(2026, 3, 28),
        )
        .await?;
        let title = [TextFragment::Text {
            text: "Позвонить".into(),
        }];
        let assignments = [
            (TaskAssignee::Unassigned, None),
            (
                TaskAssignee::Employee {
                    employee_id: selected.employee.id,
                },
                Some(selected.employee.id),
            ),
            (TaskAssignee::Issuer, Some(f.ctx.employee.id)),
        ];
        let mut created = Vec::new();
        for (assignee, assignee_id) in assignments {
            for (days, deadline) in [
                (None, None),
                (Some(0), Some(now)),
                (Some(1), Some(tomorrow)),
            ] {
                let fields = prepare_task(&context, &mut tx, &title, &[], days, assignee).await?;
                let task =
                    create_by_system(actor, &mut tx, TaskId::generate(), fields, now).await?;
                assert_eq!(task.created_by(), None);
                assert_eq!(task.client_id(), Some(client_id));
                assert_eq!(task.assignee_id(), assignee_id);
                assert_eq!(task.due_date, deadline);
                assert_eq!(task.due_date_end, None);
                assert_eq!(task.state(), TaskState::Pending);
                created.push(task);
            }
        }
        tx.commit().await?;
        let stranger = f.db.ctx().await?;
        let mut conn = f.db.pool.acquire().await?;
        for task in created {
            assert_eq!(by_id(&f.ctx, &mut conn, task.id()).await?, task);
            assert_eq!(
                code(by_id(&stranger, &mut conn, task.id()).await),
                "TASK_NOT_FOUND"
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn system_task_rejects_unavailable_assignees_foreign_clients_and_employee_actor() {
        let f = Fixture::new().await;
        let stranger = f.db.ctx().await.unwrap();
        f.db.insert_employee(&stranger).await.unwrap();
        let blocked = colleague(&f.db, f.ctx.org_id, HashSet::new()).await;
        let without_login = colleague(&f.db, f.ctx.org_id, HashSet::new()).await;
        sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
            .bind(NOW.to_sqlx())
            .bind(blocked.employee.id)
            .execute(&f.db.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE employees SET user_id = NULL WHERE id = $1")
            .bind(without_login.employee.id)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let client_id = f.client(f.ctx.org_id).await;
        let foreign_client = f.client(stranger.org_id).await;
        let system = SystemCtx {
            org_id: f.ctx.org_id,
            currency: f.ctx.currency,
        };
        let actor = Actor::System(&system);
        let fields = SystemTaskFields {
            title: fields(None).title,
            description: String::new(),
            client_id,
            assignee_id: None,
            due_in_days: None,
        };
        let mut tx = f.db.pool.begin().await.unwrap();
        let id = TaskId::generate();
        for assignee in [
            blocked.employee.id,
            without_login.employee.id,
            stranger.employee.id,
            EmployeeId::generate(),
        ] {
            let fields = SystemTaskFields {
                assignee_id: Some(assignee),
                ..fields.clone()
            };
            assert_eq!(
                code(create_by_system(actor, &mut tx, id, fields, NOW).await),
                "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE"
            );
        }
        let foreign = SystemTaskFields {
            client_id: foreign_client,
            ..fields.clone()
        };
        assert_eq!(
            code(create_by_system(actor, &mut tx, id, foreign, NOW).await),
            "CLIENT_NOT_FOUND"
        );
        let huge = SystemTaskFields {
            due_in_days: Some(u32::MAX),
            ..fields.clone()
        };
        assert_eq!(
            code(create_by_system(actor, &mut tx, id, huge, NOW).await),
            "TASK_DUE_DATE_OUT_OF_RANGE"
        );
        assert_eq!(
            code(create_by_system(Actor::Employee(&f.manager), &mut tx, id, fields, NOW).await),
            "PERMISSION_DENIED"
        );
        tx.commit().await.unwrap();
        assert_eq!(f.count("SELECT COUNT(*) FROM tasks").await, 0);
    }

    #[tokio::test]
    async fn system_task_rejects_assignee_when_concurrent_block_commits_first() {
        let f = Fixture::new().await;
        let system = SystemCtx {
            org_id: f.ctx.org_id,
            currency: f.ctx.currency,
        };
        let fields = SystemTaskFields {
            title: fields(None).title,
            description: String::new(),
            client_id: f.client(f.ctx.org_id).await,
            assignee_id: Some(f.other.employee.id),
            due_in_days: None,
        };
        let mut block_tx = f.db.pool.begin().await.unwrap();
        sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
            .bind(NOW.to_sqlx())
            .bind(f.other.employee.id)
            .execute(&mut *block_tx)
            .await
            .unwrap();
        let mut task_tx = f.db.pool.begin().await.unwrap();
        let task_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *task_tx)
            .await
            .unwrap();

        let create_task = async {
            let result = create_by_system(
                Actor::System(&system),
                &mut task_tx,
                TaskId::generate(),
                fields,
                NOW,
            )
            .await;
            assert_eq!(code(result), "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE");
            task_tx.commit().await.unwrap();
        };
        let commit_block = async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let waiting: bool =
                        sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1)) > 0")
                            .bind(task_pid)
                            .fetch_one(&f.db.pool)
                            .await
                            .unwrap();
                    if waiting {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("создание задачи должно ждать блокировку сотрудника");
            block_tx.commit().await.unwrap();
        };
        tokio::join!(create_task, commit_block);
        assert_eq!(f.count("SELECT COUNT(*) FROM tasks").await, 0);
    }

    #[tokio::test]
    async fn create_writes_pending_task_of_author_without_assignee() {
        let f = Fixture::new().await;
        let id = f.task(&f.ctx).await;

        let (created_by, assignee, status, created_at, updated_at): (
            Option<EmployeeId>,
            Option<EmployeeId>,
            String,
            jiff_sqlx::Timestamp,
            jiff_sqlx::Timestamp,
        ) = sqlx::query_as(
            "SELECT created_by, assignee_id, status, created_at, updated_at FROM tasks WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&f.db.pool)
        .await
        .unwrap();
        assert_eq!(created_by, Some(f.ctx.employee.id));
        assert_eq!(assignee, None);
        assert_eq!(status, "PENDING");
        assert_eq!((created_at.to_jiff(), updated_at.to_jiff()), (NOW, NOW));
        let task = f.loaded(id).await;
        assert_eq!(task.state(), TaskState::Pending);
        assert!(task.attachments().is_empty());

        let mut tx = f.db.pool.begin().await.unwrap();
        let repeated = create(Actor::Employee(&f.ctx), &mut tx, id, fields(None), NOW).await;
        assert_eq!(code(repeated), "TASK_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn complete_keeps_first_moment_and_reopening_clears_it() {
        let f = Fixture::new().await;
        let id = f.task(&f.ctx).await;
        let later = Timestamp::constant(1_790_000_600, 0);
        let even_later = Timestamp::constant(1_790_001_200, 0);

        f.change(&f.ctx, id, later, |t| t.complete(&f.ctx, later))
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.state(), TaskState::Completed(later));
        f.change(&f.ctx, id, even_later, |t| t.complete(&f.ctx, even_later))
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.state(), TaskState::Completed(later));

        f.change(&f.ctx, id, even_later, |t| {
            t.move_to(&f.ctx, OpenState::InProgress)
        })
        .await
        .unwrap();
        assert_eq!(f.loaded(id).await.state(), TaskState::InProgress);
        let completed_at: Option<jiff_sqlx::Timestamp> =
            sqlx::query_scalar("SELECT completed_at FROM tasks WHERE id = $1")
                .bind(id)
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
        assert!(completed_at.is_none());
    }

    #[tokio::test]
    async fn only_author_assignee_or_manager_edits_task() {
        let f = Fixture::new().await;
        let id = f.task(&f.ctx).await;
        let renamed = || TaskFields {
            title: NonBlankName::try_from("Новое".to_owned()).unwrap(),
            ..fields(None)
        };

        let denied = f
            .change(&f.other, id, NOW, |t| {
                t.move_to(&f.other, OpenState::Paused)
            })
            .await;
        assert_eq!(code(denied), "PERMISSION_DENIED");
        let denied = f
            .change(&f.other, id, NOW, |t| t.with_new(&f.other, renamed()))
            .await;
        assert_eq!(code(denied), "PERMISSION_DENIED");
        let denied = f
            .change(&f.other, id, NOW, |t| {
                t.attach(&f.other, UploadId::generate())
            })
            .await;
        assert_eq!(code(denied), "PERMISSION_DENIED");

        f.change(&f.ctx, id, NOW, |t| t.with_new(&f.ctx, renamed()))
            .await
            .unwrap();
        f.change(&f.manager, id, NOW, |t| {
            t.assign_to(&f.manager, f.other.employee.id)
        })
        .await
        .unwrap();
        f.change(&f.other, id, NOW, |t| t.complete(&f.other, NOW))
            .await
            .unwrap();
        let title: String = sqlx::query_scalar("SELECT title FROM tasks WHERE id = $1")
            .bind(id)
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
        assert_eq!(title, "Новое");
        let task = f.loaded(id).await;
        assert_eq!(task.assignee_id(), Some(f.other.employee.id));
        assert_eq!(task.state(), TaskState::Completed(NOW));

        f.change(&f.ctx, id, NOW, |t| t.unassign(&f.ctx))
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.assignee_id(), None);
    }

    #[tokio::test]
    async fn bulk_command_is_rejected_whole_if_any_task_is_foreign() {
        let f = Fixture::new().await;
        let mine = f.task(&f.ctx).await;
        let foreign = f.task(&f.other).await;

        let mut tx = f.db.pool.begin().await.unwrap();
        let moved: Result<Vec<Task>, AppError> = by_ids(&f.ctx, &mut tx, &[mine, foreign])
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.move_to(&f.ctx, OpenState::InProgress))
            .collect();
        assert_eq!(code(moved), "PERMISSION_DENIED");
        drop(tx);
        assert_eq!(
            f.count("SELECT COUNT(*) FROM tasks WHERE status = 'PENDING'")
                .await,
            2
        );
    }

    #[tokio::test]
    async fn by_ids_keeps_order_and_rejects_missing_or_foreign_task() {
        let f = Fixture::new().await;
        let first = f.task(&f.ctx).await;
        let second = f.task(&f.ctx).await;
        let stranger = f.db.ctx().await.unwrap();
        f.db.insert_employee(&stranger).await.unwrap();
        let foreign = f.task(&stranger).await;
        let mut conn = f.db.pool.acquire().await.unwrap();

        let tasks = by_ids(&f.ctx, &mut conn, &[second, first]).await.unwrap();
        assert_eq!(
            tasks.iter().map(Task::id).collect::<Vec<_>>(),
            vec![second, first]
        );
        let missing = by_ids(&f.ctx, &mut conn, &[first, TaskId::generate()]).await;
        assert_eq!(code(missing), "TASK_NOT_FOUND");
        assert_eq!(
            code(by_id(&f.ctx, &mut conn, foreign).await),
            "TASK_NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn attach_and_detach_change_attachments_of_organization_files_only() {
        let f = Fixture::new().await;
        let id = f.task(&f.ctx).await;
        let upload = f.upload(&f.ctx).await;
        let stranger = f.db.ctx().await.unwrap();
        let foreign = f.upload(&stranger).await;

        f.change(&f.ctx, id, NOW, |t| t.attach(&f.ctx, upload))
            .await
            .unwrap();
        f.change(&f.ctx, id, NOW, |t| t.attach(&f.ctx, upload))
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.attachments(), &[upload]);

        let rejected = f
            .change(&f.ctx, id, NOW, |t| t.attach(&f.ctx, foreign))
            .await;
        assert_eq!(code(rejected), "UPLOAD_NOT_FOUND");
        let missing = f
            .change(&f.ctx, id, NOW, |t| t.attach(&f.ctx, UploadId::generate()))
            .await;
        assert_eq!(code(missing), "UPLOAD_NOT_FOUND");

        f.change(&f.ctx, id, NOW, |t| t.detach(&f.ctx, upload))
            .await
            .unwrap();
        assert!(f.loaded(id).await.attachments().is_empty());
        assert_eq!(f.count("SELECT COUNT(*) FROM task_attachments").await, 0);
    }

    #[tokio::test]
    async fn parallel_attaches_keep_every_attachment() {
        let f = Arc::new(Fixture::new().await);
        let id = f.task(&f.ctx).await;
        let mut uploads = Vec::new();
        for _ in 0..4 {
            uploads.push(f.upload(&f.ctx).await);
        }
        let barrier = Arc::new(Barrier::new(uploads.len()));
        let handles: Vec<_> = uploads
            .into_iter()
            .map(|upload| {
                let (f, barrier) = (f.clone(), barrier.clone());
                tokio::spawn(async move {
                    let mut tx = f.db.pool.begin().await.unwrap();
                    let task = by_id(&f.ctx, &mut tx, id).await.unwrap();
                    barrier.wait().await;
                    task.attach(&f.ctx, upload)
                        .unwrap()
                        .save(&mut tx, NOW)
                        .await
                        .unwrap();
                    tx.commit().await.unwrap();
                })
            })
            .collect();
        for handle in handles {
            handle.await.unwrap();
        }

        assert_eq!(f.count("SELECT COUNT(*) FROM task_attachments").await, 4);
    }

    #[tokio::test]
    async fn client_of_other_organization_is_rejected_on_create_and_save() {
        let f = Fixture::new().await;
        let stranger = f.db.ctx().await.unwrap();
        let foreign = f.client(stranger.org_id).await;
        let own = f.client(f.ctx.org_id).await;

        let en = EmployeeCtx {
            lang: Lang::En,
            ..f.ctx.clone()
        };
        let mut tx = f.db.pool.begin().await.unwrap();
        let created = create(
            Actor::Employee(&en),
            &mut tx,
            TaskId::generate(),
            fields(Some(foreign)),
            NOW,
        )
        .await;
        assert_eq!(
            created.unwrap_err().to_string(),
            "CLIENT_NOT_FOUND: Client not found"
        );
        drop(tx);

        let id = f.task(&f.ctx).await;
        let saved = f
            .change(&f.ctx, id, NOW, |t| {
                t.with_new(&f.ctx, fields(Some(foreign)))
            })
            .await;
        assert_eq!(code(saved), "CLIENT_NOT_FOUND");
        assert_eq!(f.loaded(id).await.client_id(), None);
        f.change(&f.ctx, id, NOW, |t| t.with_new(&f.ctx, fields(Some(own))))
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.client_id(), Some(own));
        assert_eq!(f.count("SELECT COUNT(*) FROM tasks").await, 1);
    }

    #[tokio::test]
    async fn only_one_of_concurrent_claims_takes_unassigned_task() {
        let f = Arc::new(Fixture::new().await);
        let id = f.system_task().await;
        let barrier = Arc::new(Barrier::new(2));
        let claim = |ctx: EmployeeCtx| {
            let (f, barrier) = (f.clone(), barrier.clone());
            async move {
                let mut tx = f.db.pool.begin().await.unwrap();
                let claim = by_id(&ctx, &mut tx, id)
                    .await
                    .unwrap()
                    .assign_to(&ctx, ctx.employee.id)
                    .unwrap();
                barrier.wait().await;
                let saved = claim.save(&mut tx, NOW).await;
                if saved.is_ok() {
                    tx.commit().await.unwrap();
                }
                saved.map(|()| ctx.employee.id)
            }
        };
        let (first, second) = tokio::join!(claim(f.ctx.clone()), claim(f.other.clone()));

        let (won, lost) = match (first, second) {
            (Ok(won), Err(lost)) | (Err(lost), Ok(won)) => (won, lost),
            other => panic!("ровно один захват должен пройти: {other:?}"),
        };
        assert_eq!(lost.code(), "TASK_ALREADY_ASSIGNED");
        assert_eq!(f.loaded(id).await.assignee_id(), Some(won));
    }

    #[tokio::test]
    async fn employee_takes_system_task_before_editing_it() {
        let f = Fixture::new().await;
        let id = f.system_task().await;
        assert_eq!(f.loaded(id).await.created_by(), None);

        let other_assignee = f
            .change(&f.ctx, id, NOW, |t| {
                t.assign_to(&f.ctx, f.other.employee.id)
            })
            .await;
        assert_eq!(code(other_assignee), "PERMISSION_DENIED");
        let status = f
            .change(&f.other, id, NOW, |t| {
                t.move_to(&f.other, OpenState::InProgress)
            })
            .await;
        assert_eq!(code(status), "PERMISSION_DENIED");

        f.change(&f.ctx, id, NOW, |t| t.assign_to(&f.ctx, f.ctx.employee.id))
            .await
            .unwrap();
        f.change(&f.ctx, id, NOW, |t| t.complete(&f.ctx, NOW))
            .await
            .unwrap();
        let task = f.loaded(id).await;
        assert_eq!(task.assignee_id(), Some(f.ctx.employee.id));
        assert_eq!(task.created_by(), None);
        assert_eq!(task.state(), TaskState::Completed(NOW));
    }

    #[tokio::test]
    async fn complete_by_system_closes_open_task_of_organization_only() {
        let f = Fixture::new().await;
        let id = f.system_task().await;
        let later = Timestamp::constant(1_790_000_600, 0);
        let mut conn = f.db.pool.acquire().await.unwrap();

        complete_by_system(&mut conn, OrgId::generate(), id, NOW)
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.state(), TaskState::Pending);
        complete_by_system(&mut conn, f.ctx.org_id, id, NOW)
            .await
            .unwrap();
        complete_by_system(&mut conn, f.ctx.org_id, id, later)
            .await
            .unwrap();
        assert_eq!(f.loaded(id).await.state(), TaskState::Completed(NOW));
    }
}
