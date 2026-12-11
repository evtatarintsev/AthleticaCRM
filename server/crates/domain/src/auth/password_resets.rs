//! Восстановление пароля по ссылке из письма — аналог `PasswordResets`. Ссылка одна на пользователя: новая
//! заменяет прежнюю, действует час и срабатывает один раз. Сброс завершает все сессии пользователя.

use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, UserId};
use athletica_core::lang::Lang;
use i18n::auth::{EMPTY_NEW_PASSWORD, INVALID_PASSWORD_RESET};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use super::{
    EMPLOYEE_ACTIVE_SQL, audit, email_link, email_verifications, is_one_time_token_format,
    one_time_token, one_time_token_hash, sessions,
};
use crate::audit::AuditAction;
use crate::mail::{enqueue, password_reset_email};
use crate::passwords::password_hash;

/// Ставит в очередь письмо со ссылкой сброса на [email] на языке [lang] в момент [now], если адрес принадлежит
/// незаблокированному сотруднику и с прошлого письма прошло не меньше минуты (`request`). Иначе ничего не
/// делает: вызывающий не узнаёт, было ли письмо, чтобы ответ не раскрывал зарегистрированные адреса.
pub async fn request(
    tx: &mut PgConnection,
    email: &str,
    lang: Lang,
    now: Timestamp,
    crm_public_url: &str,
) -> Result<(), AppError> {
    let token = one_time_token();
    let recipient: Option<(String, OrgId, String)> = sqlx::query_as(&format!(
        "WITH upserted AS (
             INSERT INTO password_resets (user_id, token_hash, expires_at, last_sent_at)
             SELECT u.id, $1, $2, $3
             FROM users u JOIN employees e ON e.user_id = u.id
             WHERE u.login = $4 AND {EMPLOYEE_ACTIVE_SQL}
             ON CONFLICT (user_id) DO UPDATE
                 SET token_hash = EXCLUDED.token_hash, expires_at = EXCLUDED.expires_at,
                     last_sent_at = EXCLUDED.last_sent_at, used_at = NULL
                 WHERE password_resets.last_sent_at <= $5
             RETURNING user_id
         )
         SELECT u.login, e.org_id, e.name
         FROM upserted p JOIN users u ON u.id = p.user_id JOIN employees e ON e.user_id = p.user_id"
    ))
    .bind(one_time_token_hash(&token))
    .bind((now + SignedDuration::from_hours(1)).to_sqlx())
    .bind(now.to_sqlx())
    .bind(email)
    .bind((now - SignedDuration::from_secs(60)).to_sqlx())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((login, org_id, name)) = recipient else {
        return Ok(());
    };
    let link = email_link(crm_public_url, "reset-password", &token);
    enqueue(
        tx,
        org_id,
        &password_reset_email(&login, &name, lang, &link),
    )
    .await?;
    Ok(())
}

/// Устанавливает пароль [new_password] по токену [token] из письма в момент [now] (`reset`): расходует ссылку,
/// завершает все сессии пользователя, подтверждает ожидающий email (уведомление — момент [business_now]) и пишет
/// журнал действий с IP [client_ip]. Негодный формат, неизвестная, просроченная, использованная ссылка или
/// ссылка заблокированного сотрудника — `INVALID_PASSWORD_RESET`, пустой пароль — `EMPTY_PASSWORD` на языке
/// [lang].
pub async fn reset(
    tx: &mut PgConnection,
    token: &str,
    new_password: &str,
    lang: Lang,
    client_ip: Option<&str>,
    now: Timestamp,
    business_now: Timestamp,
) -> Result<(), AppError> {
    let invalid = || AppError::domain("INVALID_PASSWORD_RESET", INVALID_PASSWORD_RESET.get(lang));
    athletica_core::ensure!(is_one_time_token_format(token), invalid());
    athletica_core::ensure!(
        !new_password.is_empty(),
        "EMPTY_PASSWORD",
        EMPTY_NEW_PASSWORD.get(lang)
    );
    let owner: Option<(UserId, OrgId, String)> = sqlx::query_as(&format!(
        "UPDATE password_resets r SET used_at = $1
         FROM employees e
         WHERE r.token_hash = $2 AND r.used_at IS NULL AND r.expires_at > $1
             AND e.user_id = r.user_id AND {EMPLOYEE_ACTIVE_SQL}
         RETURNING r.user_id, e.org_id, e.name"
    ))
    .bind(now.to_sqlx())
    .bind(one_time_token_hash(token))
    .fetch_optional(&mut *tx)
    .await?;
    let (user_id, org_id, name) = athletica_core::ensure_some!(owner, invalid());
    sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
        .bind(password_hash(new_password)?)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sessions::delete_others(tx, user_id, None).await?;
    email_verifications::confirm_ownership(tx, user_id, client_ip, now, business_now).await?;
    audit(
        tx,
        org_id,
        user_id,
        &name,
        AuditAction::AuthPasswordReset,
        client_ip,
        None,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passwords::password_matches;
    use athletica_core::testing::TestDb;

    /// Владелец `anna@example.com` с паролем `old` и открытой сессией.
    async fn owner(db: &TestDb) -> UserId {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        sqlx::query(
            "UPDATE users SET login = 'anna@example.com', password_hash = $2 WHERE id = $1",
        )
        .bind(ctx.user_id)
        .bind(password_hash("old").unwrap())
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, refresh_jti, rotated_at)
             VALUES (gen_random_uuid(), $1, $2, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', gen_random_uuid(), '2026-01-01T00:00:00Z')",
        )
        .bind(ctx.user_id)
        .bind(ctx.org_id)
        .execute(&db.pool)
        .await
        .unwrap();
        ctx.user_id
    }

    async fn requested(db: &TestDb, email: &str, now: Timestamp) {
        let mut tx = db.pool.begin().await.unwrap();
        request(&mut tx, email, Lang::Ru, now, "https://app.example.com")
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    async fn emails(db: &TestDb) -> Vec<String> {
        sqlx::query_scalar("SELECT text_body FROM org_emails ORDER BY created_at, id")
            .fetch_all(&db.pool)
            .await
            .unwrap()
    }

    /// Токен из ссылки последнего письма.
    async fn last_token(db: &TestDb) -> String {
        let texts = emails(db).await;
        let text = texts.last().unwrap();
        let start = text.find("reset-password#token=").unwrap() + 21;
        text[start..start + 43].to_owned()
    }

    async fn reset_with(
        db: &TestDb,
        token: &str,
        password: &str,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let mut tx = db.pool.begin().await.unwrap();
        let result = reset(
            &mut tx,
            token,
            password,
            Lang::Ru,
            Some("10.0.0.9"),
            now,
            now,
        )
        .await;
        if result.is_ok() {
            tx.commit().await.unwrap();
        }
        result
    }

    async fn stored_hash(db: &TestDb, user: UserId) -> String {
        sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn request_queues_one_localized_email_and_ignores_unknown_and_blocked() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        let now = Timestamp::now();
        requested(&db, "nobody@example.com", now).await;
        assert!(emails(&db).await.is_empty());
        requested(&db, "anna@example.com", now).await;
        let texts = emails(&db).await;
        assert_eq!(texts.len(), 1);
        assert!(texts[0].contains(i18n::auth::PASSWORD_RESET_EMAIL_TITLE.ru));
        assert!(texts[0].contains("https://app.example.com/reset-password#token="));
        sqlx::query("UPDATE employees SET blocked_at = '2026-01-01T00:00:00Z' WHERE user_id = $1")
            .bind(user)
            .execute(&db.pool)
            .await
            .unwrap();
        requested(
            &db,
            "anna@example.com",
            now + SignedDuration::from_secs(120),
        )
        .await;
        assert_eq!(emails(&db).await.len(), 1);
    }

    #[tokio::test]
    async fn request_within_a_minute_is_ignored_and_later_replaces_link() {
        let db = TestDb::new().await.unwrap();
        owner(&db).await;
        let now = Timestamp::now();
        requested(&db, "anna@example.com", now).await;
        let first = last_token(&db).await;
        requested(&db, "anna@example.com", now + SignedDuration::from_secs(30)).await;
        assert_eq!(emails(&db).await.len(), 1);
        requested(&db, "anna@example.com", now + SignedDuration::from_secs(61)).await;
        assert_eq!(emails(&db).await.len(), 2);
        let second = last_token(&db).await;
        assert_eq!(
            reset_with(&db, &first, "new", now)
                .await
                .unwrap_err()
                .code(),
            "INVALID_PASSWORD_RESET"
        );
        reset_with(&db, &second, "new", now).await.unwrap();
    }

    #[tokio::test]
    async fn reset_changes_password_ends_sessions_and_audits_once() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        let now = Timestamp::now();
        requested(&db, "anna@example.com", now).await;
        let token = last_token(&db).await;
        reset_with(&db, &token, "new-secret", now).await.unwrap();
        assert!(password_matches(
            "new-secret",
            &stored_hash(&db, user).await
        ));
        let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(sessions, 0);
        let audit: (String, Option<String>) =
            sqlx::query_as("SELECT action_type, ip_address FROM audit_logs")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            audit,
            ("auth_password_reset".into(), Some("10.0.0.9".into()))
        );
        assert_eq!(
            reset_with(&db, &token, "again", now)
                .await
                .unwrap_err()
                .code(),
            "INVALID_PASSWORD_RESET",
            "ссылка срабатывает один раз"
        );
        assert!(password_matches(
            "new-secret",
            &stored_hash(&db, user).await
        ));
    }

    #[tokio::test]
    async fn expired_malformed_and_empty_password_keep_the_old_password() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        let now = Timestamp::now();
        requested(&db, "anna@example.com", now).await;
        let token = last_token(&db).await;
        let code = |result: Result<(), AppError>| result.unwrap_err().code().to_owned();
        assert_eq!(
            code(reset_with(&db, &token, "", now).await),
            "EMPTY_PASSWORD"
        );
        assert_eq!(
            code(reset_with(&db, "x", "", now).await),
            "INVALID_PASSWORD_RESET",
            "формат ссылки проверяется раньше пароля"
        );
        let late = now + SignedDuration::from_mins(61);
        assert_eq!(
            code(reset_with(&db, &token, "new", late).await),
            "INVALID_PASSWORD_RESET"
        );
        assert!(password_matches("old", &stored_hash(&db, user).await));
        reset_with(&db, &token, "new", now).await.unwrap();
    }
}
