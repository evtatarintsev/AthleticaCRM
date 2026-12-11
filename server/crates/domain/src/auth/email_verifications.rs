//! Подтверждение почты владельца по ссылке из письма — аналог `EmailVerifications` (повторная отправка —
//! [`crate::profile::resend_email_confirmation`]). Сроки ссылки — системное время [now], момент уведомления —
//! бизнес-часы [business_now], как у Kotlin (`Clock.System` и `DbNotifications(clock)`).

use athletica_core::auth::Actor;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, OrgId, UserId};
use athletica_core::lang::Lang;
use i18n::org::INVALID_EMAIL_CONFIRMATION;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;

use super::{
    AuthUser, audit, email_link, is_one_time_token_format, one_time_token, one_time_token_hash,
};
use crate::audit::AuditAction;
use crate::mail::{enqueue, registration_email};
use crate::notifications::{self, NotificationContent};

/// Итог подтверждения email по ссылке — `ConfirmResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmResult {
    /// Email подтверждён этим запросом.
    Confirmed,
    /// Email был подтверждён ранее.
    AlreadyConfirmed,
}

/// Строка подтверждения с логином и сотрудником пользователя (`select` в Kotlin).
#[derive(sqlx::FromRow)]
struct Verification {
    /// Пользователь.
    user_id: UserId,
    /// Организация.
    org_id: OrgId,
    /// Сотрудник пользователя в организации.
    employee_id: EmployeeId,
    /// Подтверждаемый адрес.
    email: String,
    /// Текущий логин пользователя.
    login: String,
    /// Имя сотрудника.
    name: String,
    /// Срок действия ссылки.
    expires_at: jiff_sqlx::Timestamp,
    /// Момент подтверждения.
    verified_at: Option<jiff_sqlx::Timestamp>,
}

/// Подтверждение с логином и сотрудником; условие и блокировка — у вызывающего.
const SELECT: &str = "
    SELECT v.user_id, v.org_id, e.id AS employee_id, v.email, u.login, e.name, v.expires_at, v.verified_at
    FROM user_email_verifications v
    JOIN users u ON u.id = v.user_id
    JOIN employees e ON e.user_id = v.user_id AND e.org_id = v.org_id";

/// Заводит ожидающее подтверждение почты зарегистрированного [user] с именем [name] в момент [now] и ставит в
/// очередь письмо на языке [lang] со ссылкой на веб-клиент [crm_public_url]; ссылка действует сутки (`register`).
pub async fn register(
    tx: &mut PgConnection,
    user: &AuthUser,
    name: &str,
    lang: Lang,
    now: Timestamp,
    crm_public_url: &str,
) -> Result<(), AppError> {
    let token = one_time_token();
    sqlx::query(
        "INSERT INTO user_email_verifications (user_id, org_id, email, token_hash, expires_at, last_sent_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(user.id)
    .bind(user.org_id)
    .bind(&user.username)
    .bind(one_time_token_hash(&token))
    .bind((now + SignedDuration::from_hours(24)).to_sqlx())
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await?;
    let link = email_link(crm_public_url, "confirm-email", &token);
    enqueue(
        tx,
        user.org_id,
        &registration_email(&user.username, name, lang, &link),
    )
    .await?;
    Ok(())
}

/// Подтверждает почту по токену [token] из письма в момент [now] (`confirm`): уже подтверждённая —
/// [`ConfirmResult::AlreadyConfirmed`]; негодный формат, неизвестная или просроченная ссылка и сменившийся логин —
/// `INVALID_EMAIL_CONFIRMATION` на языке [lang]. [client_ip] попадает в журнал действий.
pub async fn confirm(
    tx: &mut PgConnection,
    token: &str,
    lang: Lang,
    client_ip: Option<&str>,
    now: Timestamp,
    business_now: Timestamp,
) -> Result<ConfirmResult, AppError> {
    let invalid = || {
        AppError::domain(
            "INVALID_EMAIL_CONFIRMATION",
            INVALID_EMAIL_CONFIRMATION.get(lang),
        )
    };
    athletica_core::ensure!(is_one_time_token_format(token), invalid());
    let row: Option<Verification> =
        sqlx::query_as(&format!("{SELECT} WHERE v.token_hash = $1 FOR UPDATE OF v"))
            .bind(one_time_token_hash(token))
            .fetch_optional(&mut *tx)
            .await?;
    let row = athletica_core::ensure_some!(row, invalid());
    if row.verified_at.is_some() {
        return Ok(ConfirmResult::AlreadyConfirmed);
    }
    athletica_core::ensure!(
        now < row.expires_at.to_jiff() && row.email == row.login,
        invalid()
    );
    mark_verified(tx, &row, client_ip, now, business_now).await?;
    Ok(ConfirmResult::Confirmed)
}

/// Подтверждает почту пользователя [user_id], владение которой доказано иначе, чем ссылкой подтверждения (сброс
/// пароля по письму); без ожидающего подтверждения или при сменившемся логине ничего не делает
/// (`confirmOwnership`).
pub async fn confirm_ownership(
    tx: &mut PgConnection,
    user_id: UserId,
    client_ip: Option<&str>,
    now: Timestamp,
    business_now: Timestamp,
) -> Result<(), AppError> {
    let row: Option<Verification> =
        sqlx::query_as(&format!("{SELECT} WHERE v.user_id = $1 FOR UPDATE OF v"))
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    match row {
        Some(row) if row.verified_at.is_none() && row.email == row.login => {
            mark_verified(tx, &row, client_ip, now, business_now).await
        }
        _ => Ok(()),
    }
}

/// Отмечает подтверждение [row] в момент [now], уведомляет сотрудника (момент [business_now]) и пишет журнал
/// действий с IP [client_ip].
async fn mark_verified(
    tx: &mut PgConnection,
    row: &Verification,
    client_ip: Option<&str>,
    now: Timestamp,
    business_now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query("UPDATE user_email_verifications SET verified_at = $1 WHERE user_id = $2")
        .bind(now.to_sqlx())
        .bind(row.user_id)
        .execute(&mut *tx)
        .await?;
    let system = crate::org::system_ctx(tx, row.org_id).await?;
    let content = NotificationContent::EmailConfirmed {
        email: row.email.clone(),
    };
    notifications::send(
        Actor::System(&system),
        tx,
        &content,
        &[row.employee_id],
        business_now,
    )
    .await?;
    audit(
        tx,
        row.org_id,
        row.user_id,
        &row.name,
        AuditAction::AuthVerifyEmail,
        client_ip,
        Some(json!({ "email": row.email })),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;
    use uuid::Uuid;

    /// Владелец с логином `owner@example.com`, у которого заведено подтверждение почты.
    async fn registered(db: &TestDb, now: Timestamp) -> AuthUser {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        sqlx::query("UPDATE users SET login = 'owner@example.com' WHERE id = $1")
            .bind(ctx.user_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let user = AuthUser {
            id: ctx.user_id,
            org_id: ctx.org_id,
            branch_id: ctx.branch_id,
            employee_id: ctx.employee.id,
            username: "owner@example.com".into(),
        };
        let mut tx = db.pool.begin().await.unwrap();
        register(
            &mut tx,
            &user,
            "Ада",
            Lang::En,
            now,
            "https://app.example.com",
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        user
    }

    /// Токен из ссылки письма в очереди.
    async fn token(db: &TestDb) -> String {
        let text: String = sqlx::query_scalar("SELECT text_body FROM org_emails")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        let start = text.find("#token=").unwrap() + 7;
        text[start..start + 43].to_owned()
    }

    async fn confirmed(
        db: &TestDb,
        token: &str,
        now: Timestamp,
    ) -> Result<ConfirmResult, AppError> {
        let mut tx = db.pool.begin().await.unwrap();
        let result = confirm(&mut tx, token, Lang::Ru, Some("10.0.0.1"), now, now).await;
        tx.commit().await.unwrap();
        result
    }

    #[tokio::test]
    async fn register_queues_english_email_with_link_valid_for_a_day() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let user = registered(&db, now).await;
        let (to, subject, text): (Vec<String>, String, String) =
            sqlx::query_as("SELECT to_addresses, subject, text_body FROM org_emails")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(to, vec![user.username.clone()]);
        assert_eq!(subject, i18n::org::REGISTRATION_EMAIL_TITLE.en);
        let token = token(&db).await;
        assert!(text.contains(&format!(
            "https://app.example.com/confirm-email#token={token}"
        )));
        let (hash, expires): (String, jiff_sqlx::Timestamp) =
            sqlx::query_as("SELECT token_hash, expires_at FROM user_email_verifications")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(hash, one_time_token_hash(&token));
        assert_eq!(
            expires.to_jiff().as_second(),
            (now + SignedDuration::from_hours(24)).as_second()
        );
    }

    #[tokio::test]
    async fn confirm_once_notifies_and_audits_then_reports_already_confirmed() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let user = registered(&db, now).await;
        let token = token(&db).await;
        assert_eq!(
            confirmed(&db, &token, now).await.unwrap(),
            ConfirmResult::Confirmed
        );
        assert_eq!(
            confirmed(&db, &token, now).await.unwrap(),
            ConfirmResult::AlreadyConfirmed
        );
        let content: serde_json::Value = sqlx::query_scalar(
            "SELECT n.content FROM notifications n JOIN notification_recipients r ON r.notification_id = n.id WHERE r.employee_id = $1",
        )
        .bind(user.employee_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            content,
            json!({ "kind": "email_confirmed", "email": "owner@example.com" })
        );
        let audit: (String, String, String, Option<String>) =
            sqlx::query_as("SELECT username, action_type, data::text, ip_address FROM audit_logs")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            audit,
            (
                "Сотрудник".into(),
                "auth_verify_email".into(),
                r#"{"email": "owner@example.com"}"#.into(),
                Some("10.0.0.1".into())
            )
        );
        let events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM domain_events")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(events, 0, "подтверждение почты доменных событий не ставит");
    }

    #[tokio::test]
    async fn malformed_unknown_expired_and_changed_login_links_are_rejected() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let user = registered(&db, now).await;
        let token = token(&db).await;
        let invalid = |result: Result<ConfirmResult, AppError>| {
            assert_eq!(result.unwrap_err().code(), "INVALID_EMAIL_CONFIRMATION");
        };
        invalid(confirmed(&db, "short", now).await);
        invalid(confirmed(&db, &"A".repeat(43), now).await);
        invalid(confirmed(&db, &token, now + SignedDuration::from_hours(25)).await);
        sqlx::query("UPDATE users SET login = 'new@example.com' WHERE id = $1")
            .bind(user.id)
            .execute(&db.pool)
            .await
            .unwrap();
        invalid(confirmed(&db, &token, now).await);
        let verified: Option<jiff_sqlx::Timestamp> =
            sqlx::query_scalar("SELECT verified_at FROM user_email_verifications")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert!(verified.is_none());
    }

    #[tokio::test]
    async fn ownership_confirms_pending_email_only() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let user = registered(&db, now).await;
        let mut tx = db.pool.begin().await.unwrap();
        confirm_ownership(&mut tx, UserId(Uuid::now_v7()), None, now, now)
            .await
            .unwrap();
        confirm_ownership(&mut tx, user.id, None, now, now)
            .await
            .unwrap();
        confirm_ownership(&mut tx, user.id, None, now, now)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let audits: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(audits, 1);
    }
}
