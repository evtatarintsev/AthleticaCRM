//! Профиль текущего пользователя — аналог `Auth.updateMe`/`changePassword` (`DbAuth`, `AuditAuth`),
//! `EmailVerifications.resend` и `DbUserDisplaySettings`. Сроки письма подтверждения считаются по системному
//! времени, как у Kotlin (`EmailVerifications` с `Clock.System`): момент передаёт вызывающий.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{OrgId, UploadId};
use athletica_core::values::NonBlankName;
use base64ct::{Base64UrlUnpadded, Encoding};
use i18n::org::{EMAIL_VERIFICATION_UNAVAILABLE, INVALID_EMAIL_CONFIRMATION, WRONG_PASSWORD};
use i18n::uploads::UPLOAD_NOT_FOUND;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::audit::{self, AuditAction};
use crate::mail::registration_email;
use crate::passwords::{password_hash, password_matches};
use crate::uploads;

/// Меняет имя [name] и аватар [avatar_id] сотрудника пользователя [ctx]; чужой аватар — `UPLOAD_NOT_FOUND`,
/// нет сотрудника — `USER_NOT_FOUND`.
pub async fn update_me(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    name: NonBlankName,
    avatar_id: Option<UploadId>,
) -> Result<(), AppError> {
    if let Some(avatar_id) = avatar_id {
        athletica_core::ensure!(
            uploads::in_org(tx, ctx.org_id, avatar_id).await?,
            "UPLOAD_NOT_FOUND",
            UPLOAD_NOT_FOUND.get(ctx.lang)
        );
    }
    let updated = sqlx::query(
        "UPDATE employees SET name = $1, avatar_id = $2 WHERE user_id = $3 AND org_id = $4",
    )
    .bind(name.as_str())
    .bind(avatar_id)
    .bind(ctx.user_id)
    .bind(ctx.org_id)
    .execute(tx)
    .await
    .on_violation("employees_avatar_id_fkey", || {
        AppError::domain("UPLOAD_NOT_FOUND", UPLOAD_NOT_FOUND.get(ctx.lang))
    })?
    .rows_affected();
    athletica_core::ensure!(
        updated != 0,
        "USER_NOT_FOUND",
        format!("Employee not found for user='{}'", ctx.user_id)
    );
    Ok(())
}

/// Меняет пароль пользователя [ctx] с [old_password] на [new_password] и завершает остальные его сессии;
/// неверный текущий пароль — `WRONG_PASSWORD`. Пишет смену пароля в журнал аудита.
pub async fn change_password(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    old_password: &str,
    new_password: &str,
) -> Result<(), AppError> {
    // повторная смена пароля должна проверить хеш, сохранённый предыдущей транзакцией
    let stored: Option<String> =
        sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1 FOR UPDATE")
            .bind(ctx.user_id)
            .fetch_optional(&mut *tx)
            .await?;
    let stored = athletica_core::ensure_some!(stored, "USER_NOT_FOUND", "User not found");
    athletica_core::ensure!(
        password_matches(old_password, &stored),
        "WRONG_PASSWORD",
        WRONG_PASSWORD.get(ctx.lang)
    );
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(password_hash(new_password)?)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM auth_sessions WHERE user_id = $1 AND ($2::uuid IS NULL OR id <> $2)")
        .bind(ctx.user_id)
        .bind(ctx.session_id)
        .execute(&mut *tx)
        .await?;
    audit::log_action(ctx, tx, AuditAction::AuthChangePassword).await
}

/// Итог повторной отправки письма подтверждения — `ResendResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResendResult {
    /// Письмо поставлено в очередь; следующую отправку можно запросить через столько секунд.
    Queued(i32),
    /// Email уже подтверждён, письмо не отправлялось.
    AlreadyConfirmed,
    /// Предыдущее письмо отправлено недавно; повторить можно через столько секунд.
    RateLimited(i32),
}

/// Строка ожидающего подтверждения email.
#[derive(sqlx::FromRow)]
struct Verification {
    /// Организация.
    org_id: OrgId,
    /// Подтверждаемый адрес.
    email: String,
    /// Текущий логин пользователя.
    login: String,
    /// Имя сотрудника.
    name: String,
    /// Момент последней отправки.
    last_sent_at: jiff_sqlx::Timestamp,
    /// Момент подтверждения.
    verified_at: Option<jiff_sqlx::Timestamp>,
}

/// Повторно ставит в очередь письмо подтверждения email пользователя [ctx] в момент [now] со ссылкой на веб-клиент
/// [crm_public_url] (без `/` в конце): не чаще раза в минуту, новая ссылка действует сутки. Подтверждение не
/// запрашивалось — `EMAIL_VERIFICATION_UNAVAILABLE`, логин сменился — `INVALID_EMAIL_CONFIRMATION`.
pub async fn resend_email_confirmation(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    now: Timestamp,
    crm_public_url: &str,
) -> Result<ResendResult, AppError> {
    let row: Option<Verification> = sqlx::query_as(
        "SELECT v.org_id, v.email, v.last_sent_at, v.verified_at, u.login, e.name
         FROM user_email_verifications v
         JOIN users u ON u.id = v.user_id
         JOIN employees e ON e.user_id = v.user_id AND e.org_id = v.org_id
         WHERE v.user_id = $1 FOR UPDATE OF v",
    )
    .bind(ctx.user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let row = athletica_core::ensure_some!(
        row,
        "EMAIL_VERIFICATION_UNAVAILABLE",
        EMAIL_VERIFICATION_UNAVAILABLE.get(ctx.lang)
    );
    if row.verified_at.is_some() {
        return Ok(ResendResult::AlreadyConfirmed);
    }
    let remaining = retry_after_seconds(now, row.last_sent_at.to_jiff());
    if remaining > 0 {
        return Ok(ResendResult::RateLimited(remaining));
    }
    athletica_core::ensure!(
        row.email == row.login,
        "INVALID_EMAIL_CONFIRMATION",
        INVALID_EMAIL_CONFIRMATION.get(ctx.lang)
    );
    let token = one_time_token();
    sqlx::query(
        "UPDATE user_email_verifications SET token_hash = $1, expires_at = $2, last_sent_at = $3 WHERE user_id = $4",
    )
    .bind(one_time_token_hash(&token))
    .bind((now + SignedDuration::from_hours(24)).to_sqlx())
    .bind(now.to_sqlx())
    .bind(ctx.user_id)
    .execute(&mut *tx)
    .await?;
    let link = format!("{crm_public_url}/confirm-email#token={token}");
    registration_email(&row.email, &row.name, ctx.lang, &link)
        .schedule(tx, row.org_id)
        .await?;
    Ok(ResendResult::Queued(60))
}

/// Секунды до следующей отправки после отправки в [last_sent_at] на момент [now]: от 0 до 60, с округлением вверх.
fn retry_after_seconds(now: Timestamp, last_sent_at: Timestamp) -> i32 {
    let elapsed_ms = now.duration_since(last_sent_at).as_millis() as f64;
    (60.0 - elapsed_ms / 1000.0).ceil().clamp(0.0, 60.0) as i32
}

/// Новый непредсказуемый одноразовый токен для ссылки из письма: 32 случайных байта в base64url без выравнивания.
fn one_time_token() -> String {
    use argon2::password_hash::rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    Base64UrlUnpadded::encode_string(&bytes)
}

/// SHA-256 токена [token] в шестнадцатеричном виде — так токен хранится в БД.
fn one_time_token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Сохранённый JSON-документ настроек отображения пользователя [ctx]; `None` — ещё не сохранялись.
pub async fn display_settings(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
) -> Result<Option<Value>, AppError> {
    let settings: Option<Json<Value>> =
        sqlx::query_scalar("SELECT settings FROM user_display_settings WHERE user_id = $1")
            .bind(ctx.user_id)
            .fetch_optional(tx)
            .await?;
    Ok(settings.map(|settings| settings.0))
}

/// Сохраняет документ [settings] как настройки отображения пользователя [ctx]; домен его не разбирает.
pub async fn save_display_settings(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    settings: &Value,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO user_display_settings (user_id, settings) VALUES ($1, $2)
         ON CONFLICT (user_id) DO UPDATE SET settings = EXCLUDED.settings",
    )
    .bind(ctx.user_id)
    .bind(Json(settings))
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::ids::AuthSessionId;
    use athletica_core::testing::TestDb;

    async fn me(db: &TestDb) -> EmployeeCtx {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    #[tokio::test]
    async fn change_password_keeps_current_session_only() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = me(&db).await;
        let current = AuthSessionId::generate();
        let other = AuthSessionId::generate();
        ctx.session_id = Some(current);
        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
            .bind(password_hash("old").unwrap())
            .bind(ctx.user_id)
            .execute(&db.pool)
            .await
            .unwrap();
        for id in [current, other] {
            sqlx::query(
                "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, refresh_jti, rotated_at)
                 VALUES ($1, $2, $3, '2026-03-01T09:00:00Z', '2026-03-01T09:00:00Z', $1, '2026-03-01T09:00:00Z')",
            )
            .bind(id)
            .bind(ctx.user_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        }
        let mut tx = db.pool.begin().await.unwrap();
        let error = change_password(&ctx, &mut tx, "wrong", "new")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "WRONG_PASSWORD");
        change_password(&ctx, &mut tx, "old", "new").await.unwrap();
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
            .bind(ctx.user_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert!(password_matches("new", &hash));
        let left: Vec<AuthSessionId> =
            sqlx::query_scalar("SELECT id FROM auth_sessions WHERE user_id = $1")
                .bind(ctx.user_id)
                .fetch_all(&mut *tx)
                .await
                .unwrap();
        assert_eq!(left, vec![current]);
        let audit: (String, Option<String>) =
            sqlx::query_as("SELECT action_type, entity_type FROM audit_logs WHERE user_id = $1")
                .bind(ctx.user_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(audit, ("auth_change_password".into(), None));
    }

    #[tokio::test]
    async fn update_me_renames_employee() {
        let db = TestDb::new().await.unwrap();
        let ctx = me(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        update_me(
            &ctx,
            &mut tx,
            NonBlankName::try_from("Новое".to_owned()).unwrap(),
            None,
        )
        .await
        .unwrap();
        let name: String = sqlx::query_scalar("SELECT name FROM employees WHERE id = $1")
            .bind(ctx.employee.id)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(name, "Новое");
        let error = update_me(
            &ctx,
            &mut tx,
            NonBlankName::try_from("Новое".to_owned()).unwrap(),
            Some(UploadId::generate()),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "UPLOAD_NOT_FOUND");
        let foreign = db.ctx().await.unwrap();
        let foreign_file = UploadId::generate();
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, 'k', 'a.jpg', 'image/jpeg', 1)",
        )
        .bind(foreign_file)
        .bind(foreign.org_id)
        .bind(foreign.user_id)
        .execute(&db.pool)
        .await
        .unwrap();
        let error = update_me(
            &ctx,
            &mut tx,
            NonBlankName::try_from("Новое".to_owned()).unwrap(),
            Some(foreign_file),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "UPLOAD_NOT_FOUND");
    }

    #[tokio::test]
    async fn resend_queues_registration_email_once_a_minute() {
        let db = TestDb::new().await.unwrap();
        let ctx = me(&db).await;
        let login = ctx.user_id.to_string();
        let mut tx = db.pool.begin().await.unwrap();
        let now: Timestamp = "2026-03-01T09:00:00Z".parse().unwrap();
        let error = resend_email_confirmation(&ctx, &mut tx, now, "https://app.test")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMAIL_VERIFICATION_UNAVAILABLE");
        sqlx::query(
            "INSERT INTO user_email_verifications (user_id, org_id, email, token_hash, expires_at, last_sent_at)
             VALUES ($1, $2, $3, 'h', '2026-03-01T08:00:00Z', '2026-03-01T08:59:30Z')",
        )
        .bind(ctx.user_id)
        .bind(ctx.org_id)
        .bind(&login)
        .execute(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            resend_email_confirmation(&ctx, &mut tx, now, "https://app.test")
                .await
                .unwrap(),
            ResendResult::RateLimited(30)
        );
        let later = now + SignedDuration::from_secs(30);
        assert_eq!(
            resend_email_confirmation(&ctx, &mut tx, later, "https://app.test")
                .await
                .unwrap(),
            ResendResult::Queued(60)
        );
        let (to, text): (Vec<String>, String) =
            sqlx::query_as("SELECT to_addresses, text_body FROM org_emails WHERE org_id = $1")
                .bind(ctx.org_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(to, vec![login]);
        assert!(
            text.contains("https://app.test/confirm-email#token="),
            "{text}"
        );
        let (hash, expires): (String, jiff_sqlx::Timestamp) = sqlx::query_as(
            "SELECT token_hash, expires_at FROM user_email_verifications WHERE user_id = $1",
        )
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let token = text
            .split("#token=")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        assert_eq!(hash, one_time_token_hash(token));
        assert_eq!(expires.to_jiff(), later + SignedDuration::from_hours(24));
    }

    #[test]
    fn retry_after_rounds_up_and_clamps() {
        let sent = Timestamp::from_second(1_000_000).unwrap();
        let after = |ms: i64| sent + SignedDuration::from_millis(ms);
        assert_eq!(retry_after_seconds(sent, sent), 60);
        assert_eq!(retry_after_seconds(after(500), sent), 60);
        assert_eq!(retry_after_seconds(after(1_000), sent), 59);
        assert_eq!(retry_after_seconds(after(59_001), sent), 1);
        assert_eq!(retry_after_seconds(after(60_000), sent), 0);
        assert_eq!(retry_after_seconds(after(3_600_000), sent), 0);
        assert_eq!(retry_after_seconds(after(-5_000), sent), 60);
    }

    #[test]
    fn one_time_token_has_kotlin_format() {
        let token = one_time_token();
        assert_eq!(token.len(), 43);
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_eq!(
            one_time_token_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
