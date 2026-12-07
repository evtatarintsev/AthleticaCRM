//! Задачи — аналог `read/tasks` (`DbTaskListView`, `DbTaskDetailView`): список и карточка.
//!
//! Видимость — здесь же: без `CAN_VIEW_ALL_TASKS` сотрудник видит свои задачи (исполнитель или автор) и все
//! задачи организации без исполнителя; «только мои» оставляет лишь свои. Филиалов у задач нет — скоуп только по
//! организации.

use api::generated::models::{TaskListItemSchema, TaskListResponse};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{TaskStatus, db_code, from_db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, EmployeeId, TaskId, UploadId};
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use i18n::tasks::TASK_NOT_FOUND;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Deserialize;
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::uploads::UploadRow;

/// Отбор списка задач; значения уже нормализованы (пустой поиск — `None`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskListQuery {
    /// Только задачи, где сотрудник исполнитель или автор.
    pub only_mine: bool,
    /// Статусы; пусто — все.
    pub statuses: Vec<TaskStatus>,
    /// Нижняя граница начала срока.
    pub due_date_from: Option<Timestamp>,
    /// Верхняя граница начала срока.
    pub due_date_to: Option<Timestamp>,
    /// Только задачи клиента.
    pub client_id: Option<ClientId>,
    /// Подстрока заголовка или описания без учёта регистра.
    pub search_text: Option<String>,
    /// Размер страницы.
    pub limit: i32,
    /// Смещение.
    pub offset: i32,
}

/// Условия списка: `$1` — организация, `$2` — сотрудник, `$3` — «только мои», `$4` — право видеть все,
/// `$5` — статусы, `$6`/`$7` — границы срока, `$8` — клиент, `$9` — образец поиска.
const LIST_FROM: &str = "
    FROM tasks t
    LEFT JOIN employees a ON a.id = t.assignee_id
    LEFT JOIN clients cl ON cl.id = t.client_id
    WHERE t.org_id = $1
      AND (NOT $3 OR t.assignee_id = $2 OR t.created_by = $2)
      AND ($3 OR $4 OR t.assignee_id = $2 OR t.created_by = $2 OR t.assignee_id IS NULL)
      AND (cardinality($5::text[]) = 0 OR t.status = ANY($5))
      AND ($6::timestamptz IS NULL OR t.due_date >= $6)
      AND ($7::timestamptz IS NULL OR t.due_date <= $7)
      AND ($8::uuid IS NULL OR t.client_id = $8)
      AND ($9::text IS NULL OR t.title ILIKE $9 OR t.description ILIKE $9)";

/// Строка списка задач.
type ListRow = (
    TaskId,
    String,
    Option<EmployeeId>,
    Option<String>,
    Option<ClientId>,
    Option<String>,
    String,
    Option<jiff_sqlx::Timestamp>,
    Option<jiff_sqlx::Timestamp>,
);

/// Страница задач по отбору [query] с именами исполнителя и клиента, новые первыми (`DbTaskListView.page`).
pub async fn task_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &TaskListQuery,
) -> Result<TaskListResponse, AppError> {
    let statuses: Vec<String> = query.statuses.iter().map(|it| db_code(*it)).collect();
    let search = query.search_text.as_ref().map(|it| format!("%{it}%"));
    let view_all = ctx.has_permission(UserPermission::CanViewAllTasks);
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) {LIST_FROM}"))
        .bind(ctx.org_id)
        .bind(ctx.employee.id)
        .bind(query.only_mine)
        .bind(view_all)
        .bind(&statuses)
        .bind(query.due_date_from.map(|it| it.to_sqlx()))
        .bind(query.due_date_to.map(|it| it.to_sqlx()))
        .bind(query.client_id)
        .bind(&search)
        .fetch_one(&mut *conn)
        .await?;
    if total == 0 {
        return Ok(TaskListResponse {
            tasks: Vec::new(),
            total: 0,
        });
    }
    let rows: Vec<ListRow> = sqlx::query_as(&format!(
        "SELECT t.id, t.title, t.assignee_id, a.name, t.client_id, cl.name, t.status, t.due_date, t.due_date_end
         {LIST_FROM}
         ORDER BY t.created_at DESC LIMIT $10 OFFSET $11"
    ))
    .bind(ctx.org_id)
    .bind(ctx.employee.id)
    .bind(query.only_mine)
    .bind(view_all)
    .bind(&statuses)
    .bind(query.due_date_from.map(|it| it.to_sqlx()))
    .bind(query.due_date_to.map(|it| it.to_sqlx()))
    .bind(query.client_id)
    .bind(&search)
    .bind(i64::from(query.limit))
    .bind(i64::from(query.offset))
    .fetch_all(conn)
    .await?;
    let tasks = rows
        .into_iter()
        .map(
            |(
                id,
                title,
                assignee_id,
                assignee_name,
                client_id,
                client_name,
                status,
                due,
                due_end,
            )| {
                Ok(TaskListItemSchema {
                    id,
                    title,
                    assignee_id,
                    assignee_name,
                    client_id,
                    client_name,
                    status: from_db_code(&status)?,
                    due_date: due.map(|it| Instant(it.to_jiff())),
                    due_date_end: due_end.map(|it| Instant(it.to_jiff())),
                })
            },
        )
        .collect::<Result<_, AppError>>()?;
    Ok(TaskListResponse {
        tasks,
        total: i32::try_from(total).unwrap_or(i32::MAX),
    })
}

/// Карточка задачи. Своим типом, а не `TaskDetailResponse`: ссылки на вложения подписывает объектное
/// хранилище, проекция отдаёт их метаданными, ответ собирает реализация `TasksApi` (`TaskDetailRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDetailRow {
    /// Идентификатор.
    pub id: TaskId,
    /// Автор; `None` — система.
    pub created_by: Option<EmployeeId>,
    /// Имя автора.
    pub created_by_name: Option<String>,
    /// Исполнитель.
    pub assignee_id: Option<EmployeeId>,
    /// Имя исполнителя.
    pub assignee_name: Option<String>,
    /// Привязанный клиент.
    pub client_id: Option<ClientId>,
    /// Имя клиента.
    pub client_name: Option<String>,
    /// Заголовок.
    pub title: String,
    /// Описание.
    pub description: String,
    /// Статус.
    pub status: TaskStatus,
    /// Начало срока.
    pub due_date: Option<Instant>,
    /// Конец срока.
    pub due_date_end: Option<Instant>,
    /// Момент завершения.
    pub completed_at: Option<Instant>,
    /// Момент создания.
    pub created_at: Instant,
    /// Вложения в порядке идентификаторов.
    pub attachments: Vec<UploadRow>,
}

/// Вложение в JSON-агрегате карточки.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttachmentJson {
    /// Идентификатор загрузки.
    id: UploadId,
    /// Ключ объекта.
    object_key: String,
    /// Исходное имя.
    original_name: String,
    /// MIME-тип.
    content_type: String,
    /// Размер в байтах.
    size_bytes: i64,
}

/// Строка карточки.
#[derive(sqlx::FromRow)]
struct DetailRow {
    /// Идентификатор.
    id: TaskId,
    /// Автор.
    created_by: Option<EmployeeId>,
    /// Имя автора.
    created_by_name: Option<String>,
    /// Исполнитель.
    assignee_id: Option<EmployeeId>,
    /// Имя исполнителя.
    assignee_name: Option<String>,
    /// Клиент.
    client_id: Option<ClientId>,
    /// Имя клиента.
    client_name: Option<String>,
    /// Заголовок.
    title: String,
    /// Описание.
    description: String,
    /// Статус.
    status: String,
    /// Начало срока.
    due_date: Option<jiff_sqlx::Timestamp>,
    /// Конец срока.
    due_date_end: Option<jiff_sqlx::Timestamp>,
    /// Момент завершения.
    completed_at: Option<jiff_sqlx::Timestamp>,
    /// Момент создания.
    created_at: jiff_sqlx::Timestamp,
    /// Вложения.
    attachments: Json<Vec<AttachmentJson>>,
}

/// Карточка задачи [id] с именами автора, исполнителя и клиента и вложениями (`DbTaskDetailView.byId`); видимость —
/// как у списка, невидимая или чужая задача — `TASK_NOT_FOUND`.
pub async fn task_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: TaskId,
) -> Result<TaskDetailRow, AppError> {
    let row: Option<DetailRow> = sqlx::query_as(
        "SELECT
             t.id, t.created_by, cb.name AS created_by_name,
             t.assignee_id, a.name AS assignee_name,
             t.client_id, cl.name AS client_name,
             t.title, t.description, t.status, t.due_date, t.due_date_end,
             t.completed_at, t.created_at,
             (SELECT COALESCE(
                         jsonb_agg(
                             jsonb_build_object(
                                 'id', u.id,
                                 'objectKey', u.object_key,
                                 'originalName', u.original_name,
                                 'contentType', u.content_type,
                                 'sizeBytes', u.size_bytes
                             ) ORDER BY u.id
                         ),
                         '[]'::jsonb)
                FROM task_attachments ta
                JOIN uploads u ON u.id = ta.upload_id
               WHERE ta.task_id = t.id) AS attachments
         FROM tasks t
         LEFT JOIN employees cb ON cb.id = t.created_by
         LEFT JOIN employees a ON a.id = t.assignee_id
         LEFT JOIN clients cl ON cl.id = t.client_id
         WHERE t.id = $1 AND t.org_id = $2
           AND ($4 OR t.assignee_id = $3 OR t.created_by = $3 OR t.assignee_id IS NULL)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.employee.id)
    .bind(ctx.has_permission(UserPermission::CanViewAllTasks))
    .fetch_optional(conn)
    .await?;
    let row = athletica_core::ensure_some!(row, "TASK_NOT_FOUND", TASK_NOT_FOUND.ru);
    Ok(TaskDetailRow {
        id: row.id,
        created_by: row.created_by,
        created_by_name: row.created_by_name,
        assignee_id: row.assignee_id,
        assignee_name: row.assignee_name,
        client_id: row.client_id,
        client_name: row.client_name,
        title: row.title,
        description: row.description,
        status: from_db_code(&row.status)?,
        due_date: row.due_date.map(|it| Instant(it.to_jiff())),
        due_date_end: row.due_date_end.map(|it| Instant(it.to_jiff())),
        completed_at: row.completed_at.map(|it| Instant(it.to_jiff())),
        created_at: Instant(row.created_at.to_jiff()),
        attachments: row
            .attachments
            .0
            .into_iter()
            .map(|it| UploadRow {
                id: it.id,
                object_key: it.object_key,
                original_name: it.original_name,
                content_type: it.content_type,
                size_bytes: it.size_bytes,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use athletica_core::auth::EmployeePermissions;
    use athletica_core::ids::{OrgId, UserId};
    use athletica_core::testing::{TestDb, employee_ctx};

    use super::*;

    /// Организация с сотрудниками «Иван» (контекст) и «Пётр» и посторонней организацией.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        other: EmployeeCtx,
        stranger: EmployeeCtx,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let mut ctx = db.ctx().await.unwrap();
            ctx.employee.name = "Иван".into();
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
            Self {
                db,
                ctx,
                other,
                stranger,
            }
        }

        /// Задача [title] организации [org_id] автора [author] с исполнителем [assignee], созданная в момент
        /// с секундой [second].
        async fn task(
            &self,
            org_id: OrgId,
            title: &str,
            author: Option<EmployeeId>,
            assignee: Option<EmployeeId>,
            second: i64,
        ) -> TaskId {
            let id = TaskId::generate();
            sqlx::query(
                "INSERT INTO tasks (id, org_id, created_by, assignee_id, title, description, status, created_at)
                 VALUES ($1, $2, $3, $4, $5, 'Описание', 'PENDING', $6)",
            )
            .bind(id)
            .bind(org_id)
            .bind(author)
            .bind(assignee)
            .bind(title)
            .bind(Timestamp::from_second(second).unwrap().to_sqlx())
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn mine(&self, title: &str, second: i64) -> TaskId {
            self.task(
                self.ctx.org_id,
                title,
                Some(self.ctx.employee.id),
                None,
                second,
            )
            .await
        }

        async fn set(&self, id: TaskId, sql: &str) {
            sqlx::query(&format!("UPDATE tasks SET {sql} WHERE id = $1"))
                .bind(id)
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        async fn client(&self, org_id: OrgId, name: &str) -> ClientId {
            let id = ClientId::generate();
            sqlx::query(
                "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')",
            )
            .bind(id)
            .bind(org_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn titles(&self, ctx: &EmployeeCtx, query: TaskListQuery) -> Vec<String> {
            let mut conn = self.db.pool.acquire().await.unwrap();
            task_list(ctx, &mut conn, &query)
                .await
                .unwrap()
                .tasks
                .into_iter()
                .map(|it| it.title)
                .collect()
        }

        async fn detail(&self, ctx: &EmployeeCtx, id: TaskId) -> Result<TaskDetailRow, AppError> {
            let mut conn = self.db.pool.acquire().await.unwrap();
            task_detail(ctx, &mut conn, id).await
        }
    }

    fn query() -> TaskListQuery {
        TaskListQuery {
            limit: 50,
            ..TaskListQuery::default()
        }
    }

    fn viewing_all(ctx: &EmployeeCtx) -> EmployeeCtx {
        let mut ctx = ctx.clone();
        ctx.employee.permissions = EmployeePermissions {
            granted: HashSet::from([UserPermission::CanViewAllTasks]),
            ..EmployeePermissions::default()
        };
        ctx
    }

    #[tokio::test]
    async fn list_shows_own_and_unassigned_tasks_without_view_all_permission() {
        let f = Fixture::new().await;
        let (me, other) = (f.ctx.employee.id, f.other.employee.id);
        f.mine("Моя", 1).await;
        f.task(f.ctx.org_id, "Мне от Петра", Some(other), Some(me), 2)
            .await;
        f.task(
            f.ctx.org_id,
            "Чужая назначенная",
            Some(other),
            Some(other),
            3,
        )
        .await;
        f.task(f.ctx.org_id, "Чужая неназначенная", Some(other), None, 4)
            .await;
        f.task(f.ctx.org_id, "Системная", None, None, 5).await;
        f.task(
            f.stranger.org_id,
            "Другой организации",
            Some(f.stranger.employee.id),
            None,
            6,
        )
        .await;

        assert_eq!(
            f.titles(&f.ctx, query()).await,
            ["Системная", "Чужая неназначенная", "Мне от Петра", "Моя"]
        );
        assert_eq!(
            f.titles(
                &f.ctx,
                TaskListQuery {
                    only_mine: true,
                    ..query()
                }
            )
            .await,
            ["Мне от Петра", "Моя"]
        );
        let all = viewing_all(&f.ctx);
        assert_eq!(
            f.titles(&all, query()).await,
            [
                "Системная",
                "Чужая неназначенная",
                "Чужая назначенная",
                "Мне от Петра",
                "Моя"
            ]
        );
        assert_eq!(
            f.titles(
                &all,
                TaskListQuery {
                    only_mine: true,
                    ..query()
                }
            )
            .await,
            ["Мне от Петра", "Моя"]
        );
    }

    #[tokio::test]
    async fn list_filters_and_pages() {
        let f = Fixture::new().await;
        let client = f.client(f.ctx.org_id, "Анна").await;
        let milk = f.mine("Купить молоко", 1).await;
        let call = f.mine("Позвонить", 2).await;
        let described = f.mine("Без слова", 3).await;
        f.set(
            call,
            "status = 'IN_PROGRESS', due_date = '2026-12-07T10:00:00Z'",
        )
        .await;
        f.set(milk, "due_date = '2026-12-01T10:00:00Z'").await;
        f.set(described, "description = 'про МОЛОКО'").await;
        sqlx::query("UPDATE tasks SET client_id = $2 WHERE id = $1")
            .bind(call)
            .bind(client)
            .execute(&f.db.pool)
            .await
            .unwrap();

        let titles = |q: TaskListQuery| f.titles(&f.ctx, q);
        assert_eq!(
            titles(TaskListQuery {
                statuses: vec![TaskStatus::InProgress, TaskStatus::Completed],
                ..query()
            })
            .await,
            ["Позвонить"]
        );
        assert_eq!(
            titles(TaskListQuery {
                search_text: Some("молоко".into()),
                ..query()
            })
            .await,
            ["Без слова", "Купить молоко"]
        );
        assert_eq!(
            titles(TaskListQuery {
                due_date_from: Some("2026-12-05T00:00:00Z".parse().unwrap()),
                ..query()
            })
            .await,
            ["Позвонить"]
        );
        assert_eq!(
            titles(TaskListQuery {
                due_date_to: Some("2026-12-05T00:00:00Z".parse().unwrap()),
                ..query()
            })
            .await,
            ["Купить молоко"]
        );
        assert_eq!(
            titles(TaskListQuery {
                client_id: Some(client),
                ..query()
            })
            .await,
            ["Позвонить"]
        );

        let mut conn = f.db.pool.acquire().await.unwrap();
        let page = task_list(
            &f.ctx,
            &mut conn,
            &TaskListQuery {
                limit: 1,
                offset: 1,
                ..query()
            },
        )
        .await
        .unwrap();
        assert_eq!(page.total, 3);
        assert_eq!(page.tasks.len(), 1);
        assert_eq!(page.tasks[0].title, "Позвонить");
        assert_eq!(page.tasks[0].client_name.as_deref(), Some("Анна"));
        assert_eq!(page.tasks[0].status, TaskStatus::InProgress);
        let empty = task_list(
            &f.ctx,
            &mut conn,
            &TaskListQuery {
                search_text: Some("нет такого".into()),
                ..query()
            },
        )
        .await
        .unwrap();
        assert_eq!((empty.total, empty.tasks.len()), (0, 0));
    }

    #[tokio::test]
    async fn list_and_detail_join_names() {
        let f = Fixture::new().await;
        let client = f.client(f.ctx.org_id, "Анна Клиентова").await;
        let id = f
            .task(
                f.ctx.org_id,
                "С исполнителем",
                Some(f.ctx.employee.id),
                Some(f.other.employee.id),
                1,
            )
            .await;
        f.set(
            id,
            "status = 'COMPLETED', completed_at = '2026-12-07T10:00:00Z'",
        )
        .await;
        sqlx::query("UPDATE tasks SET client_id = $2 WHERE id = $1")
            .bind(id)
            .bind(client)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let lonely = f.mine("Одинокая", 2).await;

        let mut conn = f.db.pool.acquire().await.unwrap();
        let list = task_list(&f.ctx, &mut conn, &query()).await.unwrap();
        let item = &list.tasks[1];
        assert_eq!(item.assignee_name.as_deref(), Some("Пётр"));
        assert_eq!(item.client_name.as_deref(), Some("Анна Клиентова"));
        let lonely_item = &list.tasks[0];
        assert_eq!(lonely_item.id, lonely);
        assert_eq!(
            (
                lonely_item.assignee_id,
                lonely_item.assignee_name.as_deref()
            ),
            (None, None)
        );
        assert_eq!(
            (lonely_item.client_id, lonely_item.client_name.as_deref()),
            (None, None)
        );

        let detail = f.detail(&f.ctx, id).await.unwrap();
        assert_eq!(detail.created_by, Some(f.ctx.employee.id));
        assert_eq!(detail.created_by_name.as_deref(), Some("Иван"));
        assert_eq!(detail.assignee_name.as_deref(), Some("Пётр"));
        assert_eq!(detail.client_name.as_deref(), Some("Анна Клиентова"));
        assert_eq!(detail.status, TaskStatus::Completed);
        assert_eq!(
            detail.completed_at,
            Some(Instant("2026-12-07T10:00:00Z".parse().unwrap()))
        );
        assert_eq!(
            detail.created_at,
            Instant(Timestamp::from_second(1).unwrap())
        );
    }

    #[tokio::test]
    async fn detail_collects_attachments_in_id_order() {
        let f = Fixture::new().await;
        let id = f.mine("С файлами", 1).await;
        let mut uploads = Vec::new();
        for name in ["b.pdf", "a.png"] {
            let upload = UploadId::generate();
            sqlx::query(
                "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
                 VALUES ($1, $2, $3, $4, $4, 'application/pdf', 42)",
            )
            .bind(upload)
            .bind(f.ctx.org_id)
            .bind(f.ctx.user_id)
            .bind(name)
            .execute(&f.db.pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO task_attachments (task_id, upload_id) VALUES ($1, $2)")
                .bind(id)
                .bind(upload)
                .execute(&f.db.pool)
                .await
                .unwrap();
            uploads.push(UploadRow {
                id: upload,
                object_key: name.into(),
                original_name: name.into(),
                content_type: "application/pdf".into(),
                size_bytes: 42,
            });
        }
        uploads.sort_by_key(|it| it.id);

        assert_eq!(f.detail(&f.ctx, id).await.unwrap().attachments, uploads);
    }

    #[tokio::test]
    async fn detail_has_list_visibility() {
        let f = Fixture::new().await;
        let other = f.other.employee.id;
        let assigned = f
            .task(f.ctx.org_id, "Чужая", Some(other), Some(other), 1)
            .await;
        let unassigned = f
            .task(f.ctx.org_id, "Неназначенная", Some(other), None, 2)
            .await;
        let system = f.task(f.ctx.org_id, "Системная", None, None, 3).await;
        let foreign = f
            .task(
                f.stranger.org_id,
                "Другой организации",
                Some(f.stranger.employee.id),
                None,
                4,
            )
            .await;

        let code = |result: Result<TaskDetailRow, AppError>| result.unwrap_err().code().to_owned();
        assert_eq!(code(f.detail(&f.ctx, assigned).await), "TASK_NOT_FOUND");
        assert!(f.detail(&viewing_all(&f.ctx), assigned).await.is_ok());
        assert!(f.detail(&f.ctx, unassigned).await.is_ok());
        let system = f.detail(&f.ctx, system).await.unwrap();
        assert_eq!((system.created_by, system.created_by_name), (None, None));
        assert_eq!(
            code(f.detail(&viewing_all(&f.ctx), foreign).await),
            "TASK_NOT_FOUND"
        );
        assert_eq!(
            code(f.detail(&f.ctx, TaskId::generate()).await),
            "TASK_NOT_FOUND"
        );
    }
}
