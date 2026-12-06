//! Журнал действий — аналог `DbActivityLogView` и сборки ответа в `AuditRoutes`: фильтры, названия субъектов
//! (пока объект существует), локализованное описание и пагинация.

use api::generated::models::{AuditLogItem, AuditLogListResponse, AuditLogSubject, AuditLogUser};
use athletica_core::audit::AuditActionType;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{RawUuid, UserId};
use i18n::org::{AUDIT_SUBJECT_UNAVAILABLE, audit_action, audit_entity, audit_log_entry};
use sqlx::PgConnection;

/// Фильтры и страница журнала — `ActivityLogQuery`; фильтры применяются до пагинации.
pub struct AuditLogQuery {
    /// Номер страницы с нуля.
    pub page: i32,
    /// Размер страницы.
    pub page_size: i32,
    /// Код типа действия; неизвестный код фильтром не считается.
    pub action_type: Option<String>,
    /// Автор записи.
    pub user_id: Option<UserId>,
    /// Тип субъекта.
    pub entity_type: Option<String>,
    /// Начало периода (включительно), строка `timestamptz`.
    pub from: Option<String>,
    /// Конец периода (включительно), строка `timestamptz`.
    pub to: Option<String>,
}

/// Условия журнала: организация и необязательные фильтры `$2`–`$6`.
const WHERE_SQL: &str = "WHERE a.org_id = $1
      AND ($2::text IS NULL OR a.action_type = $2)
      AND ($3::uuid IS NULL OR a.user_id = $3)
      AND ($4::text IS NULL OR a.entity_type = $4)
      AND ($5::text IS NULL OR a.created_at >= $5::timestamptz)
      AND ($6::text IS NULL OR a.created_at <= $6::timestamptz)";

/// Запись журнала с названием субъекта — `ActivityLogEntry`.
#[derive(sqlx::FromRow)]
struct EntryRow {
    /// Запись.
    id: RawUuid,
    /// Автор.
    user_id: Option<RawUuid>,
    /// Имя автора на момент действия.
    username: String,
    /// Код типа действия.
    action_type: String,
    /// Тип субъекта.
    entity_type: Option<String>,
    /// Субъект.
    entity_id: Option<RawUuid>,
    /// Название субъекта, пока он существует.
    subject_title: Option<String>,
    /// Объект для перехода к субъекту (клиент документа).
    subject_target_id: Option<RawUuid>,
    /// JSON-снимок.
    data: Option<String>,
    /// IP-адрес.
    ip_address: Option<String>,
    /// Момент действия в текстовом виде PostgreSQL.
    created_at: String,
}

/// Страница журнала организации [ctx] по [query]: размер страницы — от 1 до 200, страница — не меньше нуля,
/// записи — от новых к старым.
pub async fn audit_log(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: AuditLogQuery,
) -> Result<AuditLogListResponse, AppError> {
    let page = query.page.max(0);
    let page_size = query.page_size.clamp(1, 200);
    let action_type = query
        .action_type
        .as_deref()
        .and_then(AuditActionType::from_code)
        .map(AuditActionType::code);
    let rows: Vec<EntryRow> = sqlx::query_as(&format!(
        "{SELECT_SQL}\n{WHERE_SQL}\nORDER BY a.created_at DESC, a.id DESC LIMIT $7 OFFSET $8"
    ))
    .bind(ctx.org_id)
    .bind(action_type)
    .bind(query.user_id)
    .bind(&query.entity_type)
    .bind(&query.from)
    .bind(&query.to)
    .bind(i64::from(page_size))
    .bind(i64::from(page) * i64::from(page_size))
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM audit_logs a\n{WHERE_SQL}"))
        .bind(ctx.org_id)
        .bind(action_type)
        .bind(query.user_id)
        .bind(&query.entity_type)
        .bind(&query.from)
        .bind(&query.to)
        .fetch_one(&mut *conn)
        .await?;
    let items = rows
        .into_iter()
        .map(|row| item(ctx, row))
        .collect::<Result<_, _>>()?;
    Ok(AuditLogListResponse {
        items,
        total,
        page,
        page_size,
    })
}

/// Авторы журнала организации [ctx] с последним сохранённым именем.
pub async fn audit_log_users(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<Vec<AuditLogUser>, AppError> {
    let rows: Vec<(UserId, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (user_id) user_id, username
         FROM audit_logs
         WHERE org_id = $1 AND user_id IS NOT NULL
         ORDER BY user_id, created_at DESC, id DESC",
    )
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, username)| AuditLogUser { id, username })
        .collect())
}

/// Запись [row] в ответе с локализованным описанием «автор: действие субъект [email]» — `toAuditLogItem`.
fn item(ctx: &EmployeeCtx, row: EntryRow) -> Result<AuditLogItem, AppError> {
    let action = AuditActionType::from_code(&row.action_type).ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!(
            "неизвестный тип действия {}",
            row.action_type
        ))
    })?;
    let unavailable = AUDIT_SUBJECT_UNAVAILABLE.get(ctx.lang);
    let subject = match (&row.entity_type, row.entity_id) {
        (Some(entity_type), Some(entity_id)) => Some(AuditLogSubject {
            r#type: entity_type.clone(),
            id: entity_id,
            title: row
                .subject_title
                .clone()
                .unwrap_or_else(|| unavailable.to_owned()),
            is_available: row.subject_title.is_some(),
            target_id: row.subject_target_id,
        }),
        _ => None,
    };
    let entity = audit_entity(ctx.lang, row.entity_type.as_deref());
    let subject_text = subject.as_ref().map(|subject| {
        if subject.is_available {
            format!("{entity} «{}»", subject.title)
        } else {
            format!("{entity} {unavailable}")
        }
    });
    let verified_email = if action == AuditActionType::AuthVerifyEmail {
        row.data
            .as_deref()
            .and_then(|data| serde_json::from_str::<serde_json::Value>(data).ok())
            .and_then(|data| data.get("email")?.as_str().map(str::to_owned))
    } else {
        None
    };
    let details = [
        Some(audit_action(ctx.lang, action).to_owned()),
        subject_text,
        verified_email,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    Ok(AuditLogItem {
        id: row.id,
        user_id: row.user_id,
        description: audit_log_entry(ctx.lang, &row.username, &details),
        username: row.username,
        action_type: row.action_type,
        entity_type: row.entity_type,
        entity_id: row.entity_id,
        subject,
        data: row.data,
        ip_address: row.ip_address,
        created_at: row.created_at,
    })
}

/// Выборка журнала с названиями субъектов — `DbActivityLogView.SELECT_SQL` без изменений.
const SELECT_SQL: &str = "SELECT a.id, a.org_id, a.user_id, a.username, a.action_type, a.entity_type, a.entity_id,
       a.data::text AS data, a.ip_address, a.created_at::text AS created_at,
       CASE WHEN a.entity_type = 'client_doc' THEN cd.client_id ELSE NULL END AS subject_target_id,
       CASE a.entity_type
         WHEN 'client' THEN c.name
         WHEN 'client_doc' THEN cd.name
         WHEN 'group' THEN g.name
         WHEN 'employee' THEN e.name
         WHEN 'session' THEN CASE WHEN s.id IS NULL THEN NULL
               ELSE COALESCE(sg.name || ' · ', '') || s.date::text END
         WHEN 'branch' THEN b.name
         WHEN 'hall' THEN h.name
         WHEN 'discipline' THEN d.name
         WHEN 'lead_source' THEN ls.name
         WHEN 'custom_field' THEN cfd.label
         WHEN 'subscription_tariff' THEN st.name
         WHEN 'channel_integration' THEN ci.name
         WHEN 'enrollment' THEN CASE WHEN en.id IS NULL THEN NULL
               ELSE ec.name || ' · ' || eg.name END
         WHEN 'membership' THEN m.name
         WHEN 'upload' THEN u.original_name
         ELSE NULL
       END AS subject_title
FROM audit_logs a
LEFT JOIN clients c ON a.entity_type = 'client' AND c.id = a.entity_id AND c.org_id = a.org_id
LEFT JOIN client_docs cd ON a.entity_type = 'client_doc' AND cd.id = a.entity_id AND cd.org_id = a.org_id
LEFT JOIN groups g ON a.entity_type = 'group' AND g.id = a.entity_id AND g.org_id = a.org_id
LEFT JOIN employees e ON a.entity_type = 'employee' AND e.id = a.entity_id AND e.org_id = a.org_id
LEFT JOIN sessions s ON a.entity_type = 'session' AND s.id = a.entity_id AND s.org_id = a.org_id
LEFT JOIN groups sg ON s.group_id = sg.id AND sg.org_id = s.org_id
LEFT JOIN branches b ON a.entity_type = 'branch' AND b.id = a.entity_id AND b.org_id = a.org_id
LEFT JOIN halls h ON a.entity_type = 'hall' AND h.id = a.entity_id AND h.org_id = a.org_id
LEFT JOIN disciplines d ON a.entity_type = 'discipline' AND d.id = a.entity_id AND d.org_id = a.org_id
LEFT JOIN lead_sources ls ON a.entity_type = 'lead_source' AND ls.id = a.entity_id AND ls.org_id = a.org_id
LEFT JOIN custom_field_definitions cfd ON a.entity_type = 'custom_field' AND cfd.id = a.entity_id AND cfd.org_id = a.org_id
LEFT JOIN subscription_tariffs st ON a.entity_type = 'subscription_tariff' AND st.id = a.entity_id AND st.org_id = a.org_id
LEFT JOIN channel_integrations ci ON a.entity_type = 'channel_integration' AND ci.id = a.entity_id AND ci.org_id = a.org_id
LEFT JOIN enrollments en ON a.entity_type = 'enrollment' AND en.id = a.entity_id
LEFT JOIN clients ec ON ec.id = en.client_id AND ec.org_id = a.org_id
LEFT JOIN groups eg ON eg.id = en.group_id AND eg.org_id = a.org_id
LEFT JOIN memberships m ON a.entity_type = 'membership' AND m.id = a.entity_id AND m.org_id = a.org_id
LEFT JOIN uploads u ON a.entity_type = 'upload' AND u.id = a.entity_id AND u.org_id = a.org_id";

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;
    use uuid::Uuid;

    fn query() -> AuditLogQuery {
        AuditLogQuery {
            page: 0,
            page_size: 50,
            action_type: None,
            user_id: None,
            entity_type: None,
            from: None,
            to: None,
        }
    }

    #[tokio::test]
    async fn describes_entries_and_filters() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let gone = Uuid::now_v7();
        let insert = |org,
                      action: &str,
                      entity: Option<(&str, Uuid)>,
                      data: Option<&str>,
                      at: &str| {
            sqlx::query(
                "INSERT INTO audit_logs (org_id, user_id, username, action_type, entity_type, entity_id, data, created_at)
                 VALUES ($1, $2, 'boss', $3, $4, $5, $6::jsonb, $7::timestamptz)",
            )
            .bind(org)
            .bind(ctx.user_id)
            .bind(action.to_owned())
            .bind(entity.map(|(kind, _)| kind.to_owned()))
            .bind(entity.map(|(_, id)| id))
            .bind(data.map(str::to_owned))
            .bind(at.to_owned())
        };
        let employee: Uuid = ctx.employee.id.into();
        insert(
            ctx.org_id,
            "update",
            Some(("employee", employee)),
            Some("{}"),
            "2026-01-01T10:00:00Z",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        insert(
            ctx.org_id,
            "delete",
            Some(("group", gone)),
            None,
            "2026-01-02T10:00:00Z",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        insert(
            ctx.org_id,
            "auth_verify_email",
            None,
            Some(r#"{"email":"a@b.c"}"#),
            "2026-01-03T10:00:00Z",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        insert(other.org_id, "update", None, None, "2026-01-03T10:00:00Z")
            .execute(&db.pool)
            .await
            .unwrap();
        let mut conn = db.pool.acquire().await.unwrap();

        let page = audit_log(&ctx, &mut conn, query()).await.unwrap();
        assert_eq!(page.total, 3);
        let descriptions: Vec<_> = page
            .items
            .iter()
            .map(|item| item.description.as_str())
            .collect();
        let name = sqlx::query_scalar::<_, String>("SELECT name FROM employees WHERE id = $1")
            .bind(ctx.employee.id)
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        assert_eq!(
            descriptions,
            vec![
                "boss: подтверждение email a@b.c".to_owned(),
                "boss: удаление группы Объект больше недоступен".to_owned(),
                format!("boss: изменение сотрудника «{name}»"),
            ]
        );
        assert_eq!(page.items[2].created_at, "2026-01-01 10:00:00+00");
        assert!(!page.items[1].subject.as_ref().unwrap().is_available);

        let filtered = audit_log(
            &ctx,
            &mut conn,
            AuditLogQuery {
                action_type: Some("delete".into()),
                from: Some("2026-01-02T00:00:00Z".into()),
                ..query()
            },
        )
        .await
        .unwrap();
        assert_eq!(filtered.total, 1);
        let ignored = audit_log(
            &ctx,
            &mut conn,
            AuditLogQuery {
                action_type: Some("unknown".into()),
                page: -3,
                page_size: 1,
                ..query()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            (ignored.total, ignored.items.len(), ignored.page),
            (3, 1, 0)
        );

        let users = audit_log_users(&ctx, &mut conn).await.unwrap();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].username, "boss");
    }
}
