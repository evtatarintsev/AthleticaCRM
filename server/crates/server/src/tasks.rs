//! Раздел 6 «Задачи и коммуникации», часть «Задачи и уведомления» — реализации `TasksApi` и `NotificationsApi`
//! (аналоги `routes/tasks/TaskRoutes.kt`, `routes/NotificationsRoutes.kt`).
//!
//! Команда меняет агрегат `domain::tasks` и в той же транзакции читает карточку `read::tasks`; ссылки на вложения
//! карточки подписывает хранилище после фиксации. «Сейчас» (создание, завершение, `updated_at`, прочтение
//! уведомления) — `self.clock.now()`.

use std::sync::Arc;

use api::generated::models::{
    AssignTaskRequest, AttachTaskUploadRequest, BulkUpdateTasksResponse, CreateTaskRequest,
    DetachTaskUploadRequest, MarkNotificationsReadRequest, NotificationItem,
    NotificationSubjectSchema, NotificationSubjectSchemaBusinessProcessRun,
    NotificationSubjectSchemaClient, NotificationSubjectSchemaGroup, NotificationSubjectSchemaNone,
    NotificationsResponse, TaskDetailRequest, TaskDetailResponse, TaskListRequest,
    TaskListResponse, UnassignTaskRequest, UpdateTaskRequest, UpdateTaskStatusRequest,
};
use api::generated::notifications::{NotificationsApi, notifications_routes};
use api::generated::tasks::{TasksApi, tasks_routes};
use api::support::Call;
use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::TaskStatus;
use athletica_core::errors::AppError;
use athletica_core::ids::{NotificationId, TaskId};
use athletica_core::time::Instant;
use athletica_core::values::kotlin_trim;
use axum::Router;
use domain::employees;
use domain::notifications::{self, NotificationSubject};
use domain::tasks::{self, OpenState, Task, TaskFields};
use jiff::Timestamp;
use read::tasks::{TaskDetailRow, TaskListQuery};
use sqlx::PgConnection;

use crate::state::AppState;

/// Маршруты задач и уведомлений над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    tasks_routes(state.clone(), state.clone())
        .merge(notifications_routes(state.clone(), state.clone()))
}

impl TasksApi for AppState {
    async fn assign(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssignTaskRequest,
    ) -> Result<BulkUpdateTasksResponse, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.assignee_id).await?;
        let changed = tasks::by_ids(&ctx, &mut tx, &body.task_ids)
            .await?
            .into_iter()
            .map(|task| task.assign_to(&ctx, employee.id()))
            .collect::<Result<Vec<_>, _>>()?;
        save_all(&mut tx, &changed, now).await?;
        tx.commit().await?;
        Ok(updated(&body.task_ids))
    }

    async fn attach(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AttachTaskUploadRequest,
    ) -> Result<TaskDetailResponse, AppError> {
        self.change_task(&ctx, body.task_id, |task| task.attach(&ctx, body.upload_id))
            .await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateTaskRequest,
    ) -> Result<TaskDetailResponse, AppError> {
        let now = self.clock.now();
        let fields = TaskFields {
            title: body.title,
            description: body.description,
            client_id: body.client_id,
            due_date: body.due_date.map(|it| it.0),
            due_date_end: body.due_date_end.map(|it| it.0),
        };
        let mut tx = self.db.begin().await?;
        let task = tasks::create(Actor::Employee(&ctx), &mut tx, body.id, fields, now).await?;
        if let Some(assignee) = body.assignee_id {
            let employee = employees::by_id(&ctx, &mut tx, assignee).await?;
            task.assign_to(&ctx, employee.id())?
                .save(&mut tx, now)
                .await?;
        }
        let row = read::tasks::task_detail(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        self.task_response(row).await
    }

    async fn detach(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DetachTaskUploadRequest,
    ) -> Result<TaskDetailResponse, AppError> {
        self.change_task(&ctx, body.task_id, |task| task.detach(&ctx, body.upload_id))
            .await
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TaskDetailRequest,
    ) -> Result<TaskDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let row = read::tasks::task_detail(&ctx, &mut conn, body.task_id).await?;
        drop(conn);
        self.task_response(row).await
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TaskListRequest,
    ) -> Result<TaskListResponse, AppError> {
        let query = TaskListQuery {
            only_mine: body.only_mine,
            statuses: body.statuses,
            due_date_from: body.due_date_from.map(|it| it.0),
            due_date_to: body.due_date_to.map(|it| it.0),
            client_id: body.client_id,
            search_text: body.search_text.filter(|it| !kotlin_trim(it).is_empty()),
            limit: body.limit,
            offset: body.offset,
        };
        let mut conn = self.db.acquire().await?;
        read::tasks::task_list(&ctx, &mut conn, &query).await
    }

    async fn status(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateTaskStatusRequest,
    ) -> Result<BulkUpdateTasksResponse, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let changed = tasks::by_ids(&ctx, &mut tx, &body.task_ids)
            .await?
            .into_iter()
            .map(|task| match body.status {
                TaskStatus::Completed => task.complete(&ctx, now),
                TaskStatus::Pending => task.move_to(&ctx, OpenState::Pending),
                TaskStatus::InProgress => task.move_to(&ctx, OpenState::InProgress),
                TaskStatus::Paused => task.move_to(&ctx, OpenState::Paused),
            })
            .collect::<Result<Vec<_>, _>>()?;
        save_all(&mut tx, &changed, now).await?;
        tx.commit().await?;
        Ok(updated(&body.task_ids))
    }

    async fn unassign(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UnassignTaskRequest,
    ) -> Result<BulkUpdateTasksResponse, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let changed = tasks::by_ids(&ctx, &mut tx, &body.task_ids)
            .await?
            .into_iter()
            .map(|task| task.unassign(&ctx))
            .collect::<Result<Vec<_>, _>>()?;
        save_all(&mut tx, &changed, now).await?;
        tx.commit().await?;
        Ok(updated(&body.task_ids))
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateTaskRequest,
    ) -> Result<TaskDetailResponse, AppError> {
        let fields = TaskFields {
            title: body.title,
            description: body.description,
            client_id: body.client_id,
            due_date: body.due_date.map(|it| it.0),
            due_date_end: body.due_date_end.map(|it| it.0),
        };
        self.change_task(&ctx, body.id, |task| task.with_new(&ctx, fields))
            .await
    }
}

impl AppState {
    /// Команда [command] над задачей [id] с сохранением и карточкой из той же транзакции.
    async fn change_task(
        &self,
        ctx: &EmployeeCtx,
        id: TaskId,
        command: impl FnOnce(Task) -> Result<Task, AppError>,
    ) -> Result<TaskDetailResponse, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        command(tasks::by_id(ctx, &mut tx, id).await?)?
            .save(&mut tx, now)
            .await?;
        let row = read::tasks::task_detail(ctx, &mut tx, id).await?;
        tx.commit().await?;
        self.task_response(row).await
    }

    /// Карточка задачи с подписанными ссылками на вложения (`TaskDetailRow.toResponse`).
    async fn task_response(&self, row: TaskDetailRow) -> Result<TaskDetailResponse, AppError> {
        let mut attachments = Vec::with_capacity(row.attachments.len());
        for upload in row.attachments {
            attachments.push(self.upload_response(upload).await?);
        }
        Ok(TaskDetailResponse {
            id: row.id,
            created_by: row.created_by,
            created_by_name: row.created_by_name,
            assignee_id: row.assignee_id,
            assignee_name: row.assignee_name,
            client_id: row.client_id,
            client_name: row.client_name,
            title: row.title,
            description: row.description,
            status: row.status,
            due_date: row.due_date,
            due_date_end: row.due_date_end,
            completed_at: row.completed_at,
            created_at: row.created_at,
            attachments,
        })
    }
}

/// Сохраняет изменённые задачи [changed] по порядку.
async fn save_all(tx: &mut PgConnection, changed: &[Task], now: Timestamp) -> Result<(), AppError> {
    for task in changed {
        task.save(tx, now).await?;
    }
    Ok(())
}

/// Ответ массовой команды: число переданных идентификаторов, как в Kotlin.
fn updated(ids: &[TaskId]) -> BulkUpdateTasksResponse {
    BulkUpdateTasksResponse {
        updated: i32::try_from(ids.len()).unwrap_or(i32::MAX),
    }
}

impl NotificationsApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        is_read: Option<bool>,
        id: Option<NotificationId>,
    ) -> Result<NotificationsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let notifications = notifications::of(&ctx, &mut conn, is_read, id)
            .await?
            .into_iter()
            .map(|it| NotificationItem {
                id: it.id.0.into(),
                title: it.content.title(ctx.lang),
                body: it.content.body(ctx.lang),
                subject: subject_schema(it.content.subject()),
                is_read: it.is_read,
                created_at: Instant(it.created_at),
            })
            .collect();
        let unread_count = notifications::unread_count(&ctx, &mut conn).await?;
        Ok(NotificationsResponse {
            notifications,
            unread_count,
        })
    }

    async fn mark_all_read(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        notifications::mark_all_as_read(&ctx, &mut tx, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn mark_as_read(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MarkNotificationsReadRequest,
    ) -> Result<(), AppError> {
        let ids: Vec<NotificationId> = body.ids.into_iter().map(|it| it.0.into()).collect();
        let mut tx = self.db.begin().await?;
        notifications::mark_as_read(&ctx, &mut tx, &ids, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Объект уведомления в схеме ответа.
fn subject_schema(subject: NotificationSubject) -> NotificationSubjectSchema {
    match subject {
        NotificationSubject::None => {
            NotificationSubjectSchema::None(NotificationSubjectSchemaNone {})
        }
        NotificationSubject::Group(id) => {
            NotificationSubjectSchema::Group(NotificationSubjectSchemaGroup { id })
        }
        NotificationSubject::Client(id) => {
            NotificationSubjectSchema::Client(NotificationSubjectSchemaClient { id })
        }
        NotificationSubject::BusinessProcessRun(id) => {
            NotificationSubjectSchema::BusinessProcessRun(
                NotificationSubjectSchemaBusinessProcessRun { id },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::SystemCtx;
    use athletica_core::ids::{
        BusinessProcessRunId, ClientId, EmployeeId, GroupId, OrgId, RawUuid, UploadId, UserId,
    };
    use athletica_core::lang::Lang;
    use athletica_core::testing::{TestDb, employee_ctx};
    use athletica_core::time::LocalDate;
    use athletica_core::values::NonBlankName;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use domain::notifications::NotificationContent;
    use jiff::civil::date;
    use jiff_sqlx::ToSqlx;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `TasksApi` и `NotificationsApi` по спеке.
    const OPERATIONS: [(Method, &str); 12] = [
        (Method::POST, "/api/tasks/assign"),
        (Method::POST, "/api/tasks/attach"),
        (Method::POST, "/api/tasks/create"),
        (Method::POST, "/api/tasks/detach"),
        (Method::POST, "/api/tasks/detail"),
        (Method::POST, "/api/tasks/list"),
        (Method::POST, "/api/tasks/status"),
        (Method::POST, "/api/tasks/unassign"),
        (Method::POST, "/api/tasks/update"),
        (Method::GET, "/api/notifications"),
        (Method::POST, "/api/notifications/mark-all-read"),
        (Method::POST, "/api/notifications/mark-as-read"),
    ];

    /// Момент часов сервера в тестах.
    const NOW: Timestamp = Timestamp::constant(1_790_000_000, 0);

    /// Часы, стоящие на [`NOW`].
    struct FixedClock;

    impl athletica_core::clock::Clock for FixedClock {
        fn now(&self) -> Timestamp {
            NOW
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    fn state(db: sqlx::PgPool) -> AppState {
        AppState {
            clock: Arc::new(FixedClock),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap()
        }
    }

    /// Автор с сотрудником в базе, коллега «Пётр» и посторонний из другой организации.
    async fn fixture() -> (TestDb, EmployeeCtx, EmployeeCtx, EmployeeCtx) {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let mut other = EmployeeCtx {
            user_id: UserId::generate(),
            ..employee_ctx(ctx.org_id)
        };
        other.employee.name = "Пётр".into();
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(other.user_id)
            .bind(other.user_id.to_string())
            .execute(&db.pool)
            .await
            .unwrap();
        db.insert_employee(&other).await.unwrap();
        let stranger = db.ctx().await.unwrap();
        db.insert_employee(&stranger).await.unwrap();
        (db, ctx, other, stranger)
    }

    fn create_request(id: TaskId) -> CreateTaskRequest {
        CreateTaskRequest {
            id,
            title: NonBlankName::try_from("Позвонить".to_owned()).unwrap(),
            description: String::new(),
            client_id: None,
            due_date: None,
            due_date_end: None,
            assignee_id: None,
        }
    }

    async fn upload(db: &TestDb, org_id: OrgId, user: UserId) -> UploadId {
        let id = UploadId::generate();
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, 'org/upload/a.pdf', 'a.pdf', 'application/pdf', 7)",
        )
        .bind(id)
        .bind(org_id)
        .bind(user)
        .execute(&db.pool)
        .await
        .unwrap();
        id
    }

    async fn count_tasks(db: &TestDb) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let app = crate::app(Arc::new(state(db)));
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

    #[tokio::test]
    async fn create_assigns_and_card_signs_attachments() {
        let (db, ctx, other, _) = fixture().await;
        let state = state(db.pool.clone());
        let id = TaskId::generate();

        let created = state
            .create(
                &mut call(),
                ctx.clone(),
                CreateTaskRequest {
                    assignee_id: Some(other.employee.id),
                    ..create_request(id)
                },
            )
            .await
            .unwrap();
        assert_eq!(created.assignee_name.as_deref(), Some("Пётр"));
        assert_eq!(created.created_by, Some(ctx.employee.id));
        assert_eq!(created.created_at, Instant(NOW));

        let file = upload(&db, ctx.org_id, ctx.user_id).await;
        let attached = state
            .attach(
                &mut call(),
                ctx.clone(),
                AttachTaskUploadRequest {
                    task_id: id,
                    upload_id: file,
                },
            )
            .await
            .unwrap();
        assert_eq!(attached.attachments.len(), 1);
        assert_eq!(attached.attachments[0].original_name, "a.pdf");
        assert!(
            attached.attachments[0].url.contains("/org/upload/a.pdf?")
                && attached.attachments[0].url.contains("X-Amz-Signature="),
            "{}",
            attached.attachments[0].url
        );

        let completed = state
            .status(
                &mut call(),
                other.clone(),
                UpdateTaskStatusRequest {
                    task_ids: vec![id, id],
                    status: TaskStatus::Completed,
                },
            )
            .await
            .unwrap();
        assert_eq!(completed.updated, 2);
        let card = state
            .detail(&mut call(), other, TaskDetailRequest { task_id: id })
            .await
            .unwrap();
        assert_eq!(card.status, TaskStatus::Completed);
        assert_eq!(card.completed_at, Some(Instant(NOW)));

        let detached = state
            .detach(
                &mut call(),
                ctx,
                DetachTaskUploadRequest {
                    task_id: id,
                    upload_id: file,
                },
            )
            .await
            .unwrap();
        assert!(detached.attachments.is_empty());
    }

    #[tokio::test]
    async fn foreign_assignee_client_upload_and_task_are_not_found() {
        let (db, ctx, _, stranger) = fixture().await;
        let state = state(db.pool.clone());
        let foreign_client = ClientId::generate();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Чужой', 'MALE')",
        )
        .bind(foreign_client)
        .bind(stranger.org_id)
        .execute(&db.pool)
        .await
        .unwrap();

        let foreign_assignee = state
            .create(
                &mut call(),
                ctx.clone(),
                CreateTaskRequest {
                    assignee_id: Some(stranger.employee.id),
                    ..create_request(TaskId::generate())
                },
            )
            .await;
        assert_eq!(code(foreign_assignee), "EMPLOYEE_NOT_FOUND");
        assert_eq!(count_tasks(&db).await, 0, "создание откатилось");
        let foreign = state
            .create(
                &mut call(),
                ctx.clone(),
                CreateTaskRequest {
                    client_id: Some(foreign_client),
                    ..create_request(TaskId::generate())
                },
            )
            .await;
        assert_eq!(code(foreign), "CLIENT_NOT_FOUND");

        let id = TaskId::generate();
        state
            .create(&mut call(), ctx.clone(), create_request(id))
            .await
            .unwrap();
        let updated = state
            .update(
                &mut call(),
                ctx.clone(),
                UpdateTaskRequest {
                    id,
                    title: NonBlankName::try_from("Позвонить".to_owned()).unwrap(),
                    description: String::new(),
                    client_id: Some(foreign_client),
                    due_date: None,
                    due_date_end: None,
                },
            )
            .await;
        assert_eq!(code(updated), "CLIENT_NOT_FOUND");
        let foreign_upload = upload(&db, stranger.org_id, stranger.user_id).await;
        let attached = state
            .attach(
                &mut call(),
                ctx.clone(),
                AttachTaskUploadRequest {
                    task_id: id,
                    upload_id: foreign_upload,
                },
            )
            .await;
        assert_eq!(code(attached), "UPLOAD_NOT_FOUND");
        let assigned = state
            .assign(
                &mut call(),
                ctx.clone(),
                AssignTaskRequest {
                    task_ids: vec![id],
                    assignee_id: stranger.employee.id,
                },
            )
            .await;
        assert_eq!(code(assigned), "EMPLOYEE_NOT_FOUND");

        for result in [
            state
                .detail(
                    &mut call(),
                    stranger.clone(),
                    TaskDetailRequest { task_id: id },
                )
                .await
                .map(|_| ()),
            state
                .unassign(
                    &mut call(),
                    stranger.clone(),
                    UnassignTaskRequest { task_ids: vec![id] },
                )
                .await
                .map(|_| ()),
        ] {
            assert_eq!(code(result), "TASK_NOT_FOUND");
        }
        let list = TasksApi::list(
            &state,
            &mut call(),
            stranger,
            TaskListRequest {
                only_mine: false,
                statuses: Vec::new(),
                due_date_from: None,
                due_date_to: None,
                client_id: None,
                search_text: Some("  ".into()),
                limit: 50,
                offset: 0,
            },
        )
        .await
        .unwrap();
        assert_eq!(list.total, 0);
        let card = state
            .detail(&mut call(), ctx, TaskDetailRequest { task_id: id })
            .await
            .unwrap();
        assert_eq!((card.client_id, card.attachments.len()), (None, 0));
    }

    #[tokio::test]
    async fn bulk_status_is_rejected_whole_without_rights_on_any_task() {
        let (db, ctx, other, _) = fixture().await;
        let state = state(db.pool.clone());
        let (mine, foreign) = (TaskId::generate(), TaskId::generate());
        state
            .create(&mut call(), ctx.clone(), create_request(mine))
            .await
            .unwrap();
        state
            .create(
                &mut call(),
                other.clone(),
                CreateTaskRequest {
                    assignee_id: Some(other.employee.id),
                    ..create_request(foreign)
                },
            )
            .await
            .unwrap();

        let result = state
            .status(
                &mut call(),
                ctx,
                UpdateTaskStatusRequest {
                    task_ids: vec![mine, foreign],
                    status: TaskStatus::InProgress,
                },
            )
            .await;
        assert_eq!(code(result), "PERMISSION_DENIED");
        let pending: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE status = 'PENDING'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(pending, 2);
    }

    #[tokio::test]
    async fn notifications_are_listed_in_reader_language_and_marked_read() {
        let (db, ctx, other, _) = fixture().await;
        let state = state(db.pool.clone());
        let group = GroupId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        for content in [
            NotificationContent::ClientAppLoginSuspended,
            NotificationContent::GroupScheduleChanged {
                group_id: group,
                group_name: "Йога".into(),
                effective_from: LocalDate(date(2026, 10, 12)),
                changed_by_name: "Анна".into(),
            },
        ] {
            notifications::send(
                Actor::Employee(&ctx),
                &mut tx,
                &content,
                &[ctx.employee.id],
                NOW,
            )
            .await
            .unwrap();
        }
        tx.commit().await.unwrap();
        let en = EmployeeCtx {
            lang: Lang::En,
            ..ctx.clone()
        };

        let list = NotificationsApi::list(&state, &mut call(), en.clone(), None, None)
            .await
            .unwrap();
        assert_eq!(list.unread_count, 2);
        let titles: Vec<&str> = list
            .notifications
            .iter()
            .map(|it| it.title.as_str())
            .collect();
        assert!(
            titles.contains(&"Schedule changed for group “Йога”"),
            "{titles:?}"
        );
        let schedule = list
            .notifications
            .iter()
            .find(|it| it.title.starts_with("Schedule"))
            .unwrap();
        assert_eq!(
            schedule.subject,
            NotificationSubjectSchema::Group(NotificationSubjectSchemaGroup { id: group })
        );
        assert_eq!(schedule.created_at, Instant(NOW));
        let schedule_id = NotificationId::from(schedule.id.0);
        let selected =
            NotificationsApi::list(&state, &mut call(), en.clone(), None, Some(schedule_id))
                .await
                .unwrap();
        assert_eq!(selected.notifications.len(), 1);
        assert_eq!(selected.notifications[0].id, schedule.id);
        assert!(
            NotificationsApi::list(&state, &mut call(), other, None, Some(schedule_id))
                .await
                .unwrap()
                .notifications
                .is_empty()
        );

        state
            .mark_as_read(
                &mut call(),
                en.clone(),
                MarkNotificationsReadRequest {
                    ids: vec![schedule.id, RawUuid::generate()],
                },
            )
            .await
            .unwrap();
        let unread = NotificationsApi::list(&state, &mut call(), en.clone(), Some(false), None)
            .await
            .unwrap();
        assert_eq!(unread.notifications.len(), 1);
        assert_eq!(
            unread.notifications[0].subject,
            NotificationSubjectSchema::None(NotificationSubjectSchemaNone {})
        );
        state.mark_all_read(&mut call(), en.clone()).await.unwrap();
        assert_eq!(
            NotificationsApi::list(&state, &mut call(), en, None, None)
                .await
                .unwrap()
                .unread_count,
            0
        );
    }

    #[tokio::test]
    async fn business_process_notifications_preserve_content_and_scope() {
        let (db, ctx, recipient, stranger) = fixture().await;
        let state = state(db.pool.clone());
        let system = SystemCtx {
            org_id: ctx.org_id,
            currency: ctx.currency,
        };
        let mut tx = db.pool.begin().await.unwrap();
        let run_id: BusinessProcessRunId = sqlx::query_scalar(
            "WITH process AS (
                INSERT INTO business_processes (org_id, event_type, name, draft_definition, draft_layout)
                VALUES ($1, 'MembershipExpired', 'Истечение', '{}', '{}')
                RETURNING id, event_type
             ), node AS (
                SELECT gen_random_uuid() AS id
             ), version AS (
                INSERT INTO business_process_versions
                    (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
                SELECT $1, process.id, event_type, 1, node.id,
                       jsonb_build_object('startNodeId', node.id), '{}', $2
                FROM process, node RETURNING id, process_id, event_type
             ), event AS (
                INSERT INTO domain_events (id, org_id, event_type, payload, created_at)
                SELECT gen_random_uuid(), $1, event_type, '{\"type\":\"MembershipExpired\"}', $2
                FROM version RETURNING id
             )
             INSERT INTO business_process_runs
                 (org_id, source_event_id, process_id, version_id, state, created_at)
             SELECT $1, event.id, process_id, version.id, 'FAILED', $2
             FROM event, version RETURNING id",
        )
        .bind(ctx.org_id)
        .bind(NOW.to_sqlx())
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let actor = Actor::System(&system);
        let message = NotificationContent::BusinessProcessMessage {
            title: "Проверьте абонемент".into(),
            body: "<Анна> & семья".into(),
        };
        let failure = NotificationContent::BusinessProcessFailed {
            run_id,
            error_code: "RECIPIENT_UNAVAILABLE".into(),
            explanation_ru: "Получатель недоступен.".into(),
            explanation_en: "The recipient is unavailable.".into(),
        };
        let missing = EmployeeId::generate();
        sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
            .bind(NOW.to_sqlx())
            .bind(ctx.employee.id)
            .execute(&mut *tx)
            .await
            .unwrap();
        for recipients in [
            &[][..],
            &[stranger.employee.id],
            &[ctx.employee.id],
            &[missing],
        ] {
            let error = notifications::send(actor, &mut tx, &message, recipients, NOW)
                .await
                .unwrap_err();
            assert_eq!(
                error.code(),
                "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE"
            );
        }
        let error = notifications::send(
            actor,
            &mut tx,
            &failure,
            &[recipient.employee.id, stranger.employee.id],
            NOW,
        )
        .await
        .unwrap_err();
        assert_eq!(
            error.code(),
            "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE"
        );
        let foreign = SystemCtx {
            org_id: stranger.org_id,
            ..system
        };
        let error = notifications::send(
            Actor::System(&foreign),
            &mut tx,
            &failure,
            &[stranger.employee.id],
            NOW,
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "BUSINESS_PROCESS_RUN_NOT_FOUND");
        notifications::send(actor, &mut tx, &failure, &[], NOW)
            .await
            .unwrap();
        let message_id =
            notifications::send(actor, &mut tx, &message, &[recipient.employee.id], NOW)
                .await
                .unwrap();
        let failure_id =
            notifications::send(actor, &mut tx, &failure, &[recipient.employee.id], NOW)
                .await
                .unwrap();
        tx.commit().await.unwrap();

        for (lang, failure_title, failure_body) in [
            (
                Lang::Ru,
                "Бизнес-процесс завершился с ошибкой",
                "Причина (RECIPIENT_UNAVAILABLE): Получатель недоступен.",
            ),
            (
                Lang::En,
                "Business process failed",
                "Reason (RECIPIENT_UNAVAILABLE): The recipient is unavailable.",
            ),
        ] {
            let reader = EmployeeCtx {
                lang,
                ..recipient.clone()
            };
            let list = NotificationsApi::list(&state, &mut call(), reader, None, None)
                .await
                .unwrap();
            assert_eq!(list.unread_count, 2);
            assert_eq!(list.notifications.len(), 2);
            let message = list
                .notifications
                .iter()
                .find(|it| it.id.0 == message_id.0)
                .unwrap();
            assert_eq!(message.title, "Проверьте абонемент");
            assert_eq!(message.body, "<Анна> & семья");
            assert_eq!(
                message.subject,
                NotificationSubjectSchema::None(NotificationSubjectSchemaNone {})
            );
            let failure = list
                .notifications
                .iter()
                .find(|it| it.id.0 == failure_id.0)
                .unwrap();
            assert_eq!(failure.title, failure_title);
            assert_eq!(failure.body, failure_body);
            assert_eq!(
                serde_json::to_value(&failure.subject).unwrap(),
                serde_json::json!({ "type": "business_process_run", "id": run_id })
            );
        }
        for other in [ctx, stranger] {
            let list = NotificationsApi::list(&state, &mut call(), other, None, None)
                .await
                .unwrap();
            assert_eq!(list.unread_count, 0);
            assert!(list.notifications.is_empty());
        }
        let stored: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM notifications")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(stored, 2);
    }
}
