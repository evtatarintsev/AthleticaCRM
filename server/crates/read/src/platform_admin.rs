//! Межорганизационные проекции для выделенного интерфейса оператора.

use api::generated::models::{
    AdminAction, AdminAdjustment, AdminAuditEntry, AdminOrganization, AdminRetryResult,
    AdminSeedResult, AdminStats, AdminTargetKind, AdminUser,
};
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, RawUuid, UserId, parse_uuid};
use athletica_core::money::{Currency, Money};
use jiff::Timestamp;
use jiff_sqlx::Timestamp as SqlTimestamp;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::{PgConnection, types::Json};

/// Три счётчика по состоянию на [now], с включённой границей последних 30 суток.
pub async fn stats(conn: &mut PgConnection, now: Timestamp) -> Result<AdminStats, AppError> {
    let (total, recent, negative) = sqlx::query_as(
        "SELECT count(*),
                count(*) FILTER (WHERE o.created_at BETWEEN $1::timestamptz - interval '720 hours' AND $1),
                count(*) FILTER (WHERE COALESCE(b.balance, 0) < 0)
         FROM organizations o
         LEFT JOIN (SELECT org_id, sum(amount) AS balance FROM org_balance_journal GROUP BY org_id) b
         ON b.org_id = o.id",
    )
    .bind(now.to_sqlx())
    .fetch_one(conn)
    .await?;
    Ok(AdminStats {
        total,
        recent,
        negative,
    })
}

/// Организации в порядке названия и UUID. UUID ищется точно, текст — буквальной подстрокой.
pub async fn organizations(
    conn: &mut PgConnection,
    query: Option<&str>,
    negative: bool,
) -> Result<Vec<AdminOrganization>, AppError> {
    let id = query.and_then(parse_uuid).map(OrgId::from);
    let query = query.filter(|_| id.is_none());
    list(conn, id, query, negative).await
}

/// Карточка организации [id].
pub async fn organization(
    conn: &mut PgConnection,
    id: OrgId,
) -> Result<AdminOrganization, AppError> {
    list(conn, Some(id), None, false)
        .await?
        .pop()
        .ok_or(AppError::NotFound)
}

/// Точное совпадение логина [login].
pub async fn user(conn: &mut PgConnection, login: &str) -> Result<AdminUser, AppError> {
    let (id, login) = sqlx::query_as("SELECT id, login FROM users WHERE login = $1")
        .bind(login)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| AppError::domain("ADMIN_USER_NOT_FOUND", "Пользователь не найден"))?;
    Ok(AdminUser { id, login })
}

/// Общая проекция списка и карточки. Владелец может отсутствовать.
async fn list(
    conn: &mut PgConnection,
    id: Option<OrgId>,
    query: Option<&str>,
    negative: bool,
) -> Result<Vec<AdminOrganization>, AppError> {
    let rows: Vec<(OrgId, String, String, Option<String>, Decimal)> = sqlx::query_as(
        "SELECT o.id, o.name, o.currency, owner.login, COALESCE(b.balance, 0)
         FROM organizations o
         LEFT JOIN LATERAL (
             SELECT u.login FROM employees e JOIN users u ON u.id = e.user_id
             WHERE e.org_id = o.id AND e.is_owner AND e.blocked_at IS NULL
             ORDER BY u.login LIMIT 1
         ) owner ON true
         LEFT JOIN LATERAL (
             SELECT sum(j.amount) AS balance FROM org_balance_journal j WHERE j.org_id = o.id
         ) b ON true
         WHERE ($1::uuid IS NULL OR o.id = $1)
           AND ($2::text IS NULL OR strpos(lower(o.name), lower($2)) > 0
                OR EXISTS (
                    SELECT 1 FROM employees e JOIN users u ON u.id = e.user_id
                    WHERE e.org_id = o.id AND e.is_owner AND e.blocked_at IS NULL
                      AND strpos(lower(u.login), lower($2)) > 0
                ))
           AND (NOT $3 OR COALESCE(b.balance, 0) < 0)
         ORDER BY o.name, o.id",
    )
    .bind(id)
    .bind(query)
    .bind(negative)
    .fetch_all(conn)
    .await?;
    rows.into_iter()
        .map(|(id, name, currency, owner_login, balance)| {
            let currency = Currency::from_code(currency.trim())?;
            Ok(AdminOrganization {
                id,
                name,
                owner_login,
                currency,
                balance: Money::from_db(balance, currency)?.minor_units.to_string(),
            })
        })
        .collect()
}

/// Страница журнала с применением всех заданных фильтров.
pub async fn audit(
    conn: &mut PgConnection,
    operator: Option<&str>,
    org_id: Option<OrgId>,
    user: Option<&str>,
    action: Option<AdminAction>,
    before: Option<RawUuid>,
) -> Result<Vec<AdminAuditEntry>, AppError> {
    let user_id = user.and_then(parse_uuid).map(UserId::from);
    let rows: Vec<AuditRow> = sqlx::query_as(
        "SELECT id, time, operator, action, target, org_id, user_id, login, event_id, reason,
                details->'adjustment' AS adjustment, details->'demo' AS demo, details->'retry' AS retry
         FROM platform_admin_audit
         WHERE ($1::text IS NULL OR operator = $1)
           AND ($2::uuid IS NULL OR org_id = $2)
           AND ($3::text IS NULL OR login = $3 OR user_id = $4)
           AND ($5::jsonb IS NULL OR action = $5)
           AND ($6::uuid IS NULL OR id < $6)
         ORDER BY id DESC LIMIT 50",
    )
    .bind(operator)
    .bind(org_id)
    .bind(user)
    .bind(user_id)
    .bind(action.map(Json))
    .bind(before)
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| row.entry()).collect())
}

/// Данные записи журнала, включая только предусмотренные схемой результаты.
#[derive(sqlx::FromRow)]
struct AuditRow {
    id: RawUuid,
    time: SqlTimestamp,
    operator: String,
    action: Json<AdminAction>,
    target: Json<AdminTargetKind>,
    org_id: Option<OrgId>,
    user_id: Option<UserId>,
    login: Option<String>,
    event_id: Option<RawUuid>,
    reason: Option<String>,
    adjustment: Option<Json<AdminAdjustment>>,
    demo: Option<Json<AdminSeedResult>>,
    retry: Option<Json<AdminRetryResult>>,
}

impl AuditRow {
    /// Представление записи для API.
    fn entry(self) -> AdminAuditEntry {
        AdminAuditEntry {
            id: self.id,
            time: self.time.to_jiff().into(),
            operator: self.operator,
            action: self.action.0,
            target: self.target.0,
            org_id: self.org_id,
            user_id: self.user_id,
            login: self.login,
            event_id: self.event_id,
            succeeded: self.reason.is_none(),
            reason: self.reason,
            adjustment: self.adjustment.map(|value| value.0),
            demo: self.demo.map(|value| value.0),
            retry: self.retry.map(|value| value.0),
        }
    }
}
