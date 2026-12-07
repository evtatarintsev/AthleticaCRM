//! Вход, регистрация и одноразовые ссылки из писем — аналог `domain/auth` Kotlin (`DbAuth`, `AuditAuth`,
//! `DbAuthSessions`, `EmailVerifications`, `PasswordResets`, `OneTimeToken`). Блокировка входа, сроки сессий и
//! ссылок считаются по системному времени, как у Kotlin (`Clock.System`, `JwtConfig.now()`): момент передаёт
//! вызывающий, бизнес-часы сюда не подставляются.

pub mod email_verifications;
pub mod password_resets;
pub mod sessions;
pub mod sign_up;

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, EmployeeId, OrgId, UserId};
use athletica_core::lang::Lang;
use base64ct::{Base64UrlUnpadded, Encoding};
use i18n::auth::LOGIN_TEMPORARILY_LOCKED;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::audit::AuditAction;
use crate::passwords::password_matches;

/// Число неверных паролей подряд, после которого вход под логином временно отклоняется — `MAX_FAILED_LOGINS`.
pub const MAX_FAILED_LOGINS: i32 = 10;

/// Срок блокировки входа, отсчитываемый от последней неверной попытки — `LOGIN_LOCK_DURATION`.
pub const LOGIN_LOCK_DURATION: SignedDuration = SignedDuration::from_mins(15);

/// Сотрудник может работать в системе: логин выдан и сотрудник не заблокирован — `EmployeeAccessSql.ACTIVE`.
pub const EMPLOYEE_ACTIVE_SQL: &str = "(e.user_id IS NOT NULL AND e.blocked_at IS NULL)";

/// Хеш, против которого проверяется пароль несуществующего логина, чтобы время ответа не выдавало, есть ли
/// такой логин (`dummyHash` в `DbAuth`): argon2id с параметрами [`crate::passwords`] от `dummy-password`.
const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$uYqFpEt/w+GQU58+TZtUrA$9O0m6LvZcr2Cs49uiI5kxWLITQ4yw0LGODGZAer9Cv4";

/// Пользователь, прошедший проверку, в филиале входа — `AuthenticatedUser`: из него выпускаются токены.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    /// Пользователь.
    pub id: UserId,
    /// Организация сотрудника пользователя.
    pub org_id: OrgId,
    /// Филиал входа; нулевой — филиал ещё не выбран (`BranchId.notSelected()`).
    pub branch_id: BranchId,
    /// Сотрудник пользователя.
    pub employee_id: EmployeeId,
    /// Логин — адрес почты.
    pub username: String,
}

/// Ошибка неверных логина или пароля и неизвестного пользователя — `UserNotFound`; её засчитывает
/// [`record_failed_login`].
pub fn user_not_found(message: impl Into<String>) -> AppError {
    AppError::domain("USER_NOT_FOUND", message)
}

/// Пользователь [username] с паролем [password] в филиале [branch_id] на момент [now] (`verifyCredentials`):
/// заблокированный логин — `LOGIN_TEMPORARILY_LOCKED` на языке [lang] до проверки пароля; неизвестный логин,
/// заблокированный сотрудник и неверный пароль — одна ошибка `USER_NOT_FOUND`. Пароль несуществующего логина
/// проверяется против фиктивного хеша. Успешная проверка обнуляет счётчик неверных паролей.
pub async fn verify_credentials(
    tx: &mut PgConnection,
    username: &str,
    password: &str,
    branch_id: BranchId,
    lang: Lang,
    now: Timestamp,
) -> Result<AuthUser, AppError> {
    let locked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM login_failures WHERE login = $1 AND failed_count >= $2 AND last_failed_at > $3)",
    )
    .bind(username)
    .bind(MAX_FAILED_LOGINS)
    .bind((now - LOGIN_LOCK_DURATION).to_sqlx())
    .fetch_one(&mut *tx)
    .await?;
    athletica_core::ensure!(
        !locked,
        "LOGIN_TEMPORARILY_LOCKED",
        LOGIN_TEMPORARILY_LOCKED.get(lang)
    );
    let found: Option<(UserId, String, String, EmployeeId, OrgId)> = sqlx::query_as(&format!(
        "SELECT u.id, u.login, u.password_hash, e.id, e.org_id
         FROM users u JOIN employees e ON e.user_id = u.id
         WHERE u.login = $1 AND {EMPLOYEE_ACTIVE_SQL}"
    ))
    .bind(username)
    .fetch_optional(&mut *tx)
    .await?;
    let stored = found.as_ref().map_or(DUMMY_HASH, |row| row.2.as_str());
    let valid = password_matches(password, stored);
    let Some((id, login, _, employee_id, org_id)) = found.filter(|_| valid) else {
        return Err(user_not_found("User with given credentials not found"));
    };
    sqlx::query("DELETE FROM login_failures WHERE login = $1")
        .bind(username)
        .execute(tx)
        .await?;
    Ok(AuthUser {
        id,
        org_id,
        branch_id,
        employee_id,
        username: login,
    })
}

/// Засчитывает неверный пароль для логина [username] на момент [now] и удаляет неудачи старше срока блокировки
/// (`recordFailedLogin`); на [`MAX_FAILED_LOGINS`]-й неудаче пишет предупреждение без логина в журнал.
pub async fn record_failed_login(
    tx: &mut PgConnection,
    username: &str,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM login_failures WHERE last_failed_at <= $1")
        .bind((now - LOGIN_LOCK_DURATION).to_sqlx())
        .execute(&mut *tx)
        .await?;
    let failed: i32 = sqlx::query_scalar(
        "INSERT INTO login_failures (login, failed_count, last_failed_at) VALUES ($1, 1, $2)
         ON CONFLICT (login) DO UPDATE SET failed_count = login_failures.failed_count + 1, last_failed_at = $2
         RETURNING failed_count",
    )
    .bind(username)
    .bind(now.to_sqlx())
    .fetch_one(tx)
    .await?;
    if failed == MAX_FAILED_LOGINS {
        tracing::warn!(
            "Вход под логином временно заблокирован после {MAX_FAILED_LOGINS} неверных паролей"
        );
    }
    Ok(())
}

/// Действующий пользователь [id] в филиале [branch_id] (`userById`); нет или сотрудник заблокирован —
/// `USER_NOT_FOUND`.
pub async fn user_by_id(
    tx: &mut PgConnection,
    id: UserId,
    branch_id: BranchId,
) -> Result<AuthUser, AppError> {
    let found: Option<(String, EmployeeId, OrgId)> = sqlx::query_as(&format!(
        "SELECT u.login, e.id, e.org_id
         FROM users u JOIN employees e ON e.user_id = u.id
         WHERE u.id = $1 AND {EMPLOYEE_ACTIVE_SQL}"
    ))
    .bind(id)
    .fetch_optional(tx)
    .await?;
    let (username, employee_id, org_id) = athletica_core::ensure_some!(
        found,
        user_not_found(format!("User with id='{id}' not found"))
    );
    Ok(AuthUser {
        id,
        org_id,
        branch_id,
        employee_id,
        username,
    })
}

/// Вход сотрудника [ctx] (служебный контекст проверки пароля) в его филиал — `DbAuth.login` после проверки
/// пароля и `AuditAuth.login`: филиал недоступен — `BRANCH_ACCESS_DENIED`, иначе событие входа в журнал действий.
pub async fn login(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    ensure_branch_available(ctx, tx, ctx.branch_id).await?;
    crate::audit::log_action(ctx, tx, AuditAction::AuthLogin).await
}

/// Пользователь [ctx] в филиале [branch_id] для перевыпуска токенов — `DbAuth.switchBranch`: филиал должен быть
/// среди доступных сотруднику в его организации, иначе `BRANCH_ACCESS_DENIED`.
pub async fn switch_branch(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    branch_id: BranchId,
) -> Result<AuthUser, AppError> {
    ensure_branch_available(ctx, tx, branch_id).await?;
    user_by_id(tx, ctx.user_id, branch_id).await
}

/// Выход: завершает сессию запроса [ctx], если она есть, и пишет событие выхода — `DbAuth.logout` с
/// `AuditAuth.logout`.
pub async fn logout(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    if let Some(session_id) = ctx.session_id {
        sessions::delete(tx, session_id, ctx.user_id, ctx.lang).await?;
    }
    crate::audit::log_action(ctx, tx, AuditAction::AuthLogout).await
}

/// Филиал [branch_id] — филиал организации [ctx], доступный её сотруднику (`Branches.list` в `DbAuth`); иначе
/// `BRANCH_ACCESS_DENIED`.
async fn ensure_branch_available(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    branch_id: BranchId,
) -> Result<(), AppError> {
    let in_org: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM branches WHERE id = $1 AND org_id = $2)")
            .bind(branch_id)
            .bind(ctx.org_id)
            .fetch_one(conn)
            .await?;
    athletica_core::ensure!(
        in_org && ctx.employee.available_branches.contains(branch_id),
        "BRANCH_ACCESS_DENIED",
        "Access to branch denied"
    );
    Ok(())
}

/// Пишет в журнал действий событие [action] пользователя [user_id] организации [org_id] от имени [username] с
/// IP [client_ip] и снимком [data] — `AuditEvent` без сотрудника запроса (вход, регистрация, ссылки из писем).
pub async fn audit(
    tx: &mut PgConnection,
    org_id: OrgId,
    user_id: UserId,
    username: &str,
    action: AuditAction,
    client_ip: Option<&str>,
    data: Option<Value>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO audit_logs (org_id, user_id, username, action_type, data, ip_address)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(org_id)
    .bind(user_id)
    .bind(username)
    .bind(action.code())
    .bind(data.map(Json))
    .bind(client_ip)
    .execute(tx)
    .await?;
    Ok(())
}

/// Новый непредсказуемый одноразовый токен для ссылки из письма: 32 случайных байта в base64url без
/// выравнивания — `newOneTimeToken`.
pub fn one_time_token() -> String {
    use argon2::password_hash::rand_core::{OsRng, RngCore};
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    Base64UrlUnpadded::encode_string(&bytes)
}

/// SHA-256 токена [token] в шестнадцатеричном виде — так токен хранится в БД (`oneTimeTokenHash`).
pub fn one_time_token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Имеет ли [token] формат [`one_time_token`] — проверка до обращения к БД (`isOneTimeTokenFormat`).
pub fn is_one_time_token_format(token: &str) -> bool {
    token.len() == 43
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Ссылка на страницу [page] веб-клиента [crm_public_url] (без `/` в конце) с токеном [token] во фрагменте —
/// `EmailVerificationConfig.link`.
pub fn email_link(crm_public_url: &str, page: &str, token: &str) -> String {
    format!("{crm_public_url}/{page}#token={token}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    /// Пользователь `owner@example.com` с паролем `secret-1` и действующим сотрудником-владельцем.
    async fn owner(db: &TestDb) -> AuthUser {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        sqlx::query(
            "UPDATE users SET login = 'owner@example.com', password_hash = $2 WHERE id = $1",
        )
        .bind(ctx.user_id)
        .bind(crate::passwords::password_hash("secret-1").unwrap())
        .execute(&db.pool)
        .await
        .unwrap();
        AuthUser {
            id: ctx.user_id,
            org_id: ctx.org_id,
            branch_id: ctx.branch_id,
            employee_id: ctx.employee.id,
            username: "owner@example.com".into(),
        }
    }

    async fn verify(db: &TestDb, password: &str, now: Timestamp) -> Result<AuthUser, AppError> {
        let mut tx = db.pool.begin().await.unwrap();
        let result = verify_credentials(
            &mut tx,
            "owner@example.com",
            password,
            BranchId(uuid::Uuid::nil()),
            Lang::Ru,
            now,
        )
        .await;
        tx.commit().await.unwrap();
        result
    }

    async fn fail(db: &TestDb, login: &str, now: Timestamp) {
        let mut tx = db.pool.begin().await.unwrap();
        record_failed_login(&mut tx, login, now).await.unwrap();
        tx.commit().await.unwrap();
    }

    fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[test]
    fn dummy_hash_is_a_valid_argon2id_hash() {
        assert!(password_matches("dummy-password", DUMMY_HASH));
        assert!(!password_matches("other", DUMMY_HASH));
    }

    #[test]
    fn one_time_tokens_have_kotlin_format() {
        let token = one_time_token();
        assert!(is_one_time_token_format(&token), "{token}");
        assert_ne!(token, one_time_token());
        assert!(!is_one_time_token_format("short"));
        assert!(!is_one_time_token_format(&format!("{}=", &token[..42])));
        assert_eq!(
            one_time_token_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[tokio::test]
    async fn verify_accepts_correct_password_and_rejects_others_alike() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        let now = Timestamp::now();
        let found = verify(&db, "secret-1", now).await.unwrap();
        assert_eq!((found.id, found.employee_id), (user.id, user.employee_id));
        assert_eq!(code(verify(&db, "wrong", now).await), "USER_NOT_FOUND");
        let mut tx = db.pool.begin().await.unwrap();
        let unknown = verify_credentials(
            &mut tx,
            "nobody@example.com",
            "secret-1",
            user.branch_id,
            Lang::Ru,
            now,
        )
        .await;
        assert_eq!(code(unknown), "USER_NOT_FOUND");
    }

    #[tokio::test]
    async fn blocked_employee_cannot_sign_in() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        sqlx::query("UPDATE employees SET blocked_at = '2026-01-01T00:00:00Z' WHERE id = $1")
            .bind(user.employee_id)
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            code(verify(&db, "secret-1", Timestamp::now()).await),
            "USER_NOT_FOUND"
        );
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(user_by_id(&mut tx, user.id, user.branch_id).await),
            "USER_NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn ten_failures_lock_even_correct_password_for_fifteen_minutes() {
        let db = TestDb::new().await.unwrap();
        owner(&db).await;
        let now = Timestamp::now();
        for _ in 0..9 {
            fail(&db, "owner@example.com", now).await;
        }
        verify(&db, "secret-1", now).await.unwrap();
        for _ in 0..10 {
            fail(&db, "owner@example.com", now).await;
        }
        let locked = verify(&db, "secret-1", now).await.unwrap_err();
        assert_eq!(locked.code(), "LOGIN_TEMPORARILY_LOCKED");
        assert!(locked.to_string().contains("15 минут"));
        let later = now + LOGIN_LOCK_DURATION + SignedDuration::from_secs(1);
        verify(&db, "secret-1", later).await.unwrap();
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM login_failures")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(left, 0, "успешный вход обнуляет счётчик");
    }

    #[tokio::test]
    async fn unknown_login_is_locked_like_existing_one() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        for _ in 0..10 {
            fail(&db, "ghost@example.com", now).await;
        }
        let mut tx = db.pool.begin().await.unwrap();
        let result = verify_credentials(
            &mut tx,
            "ghost@example.com",
            "x",
            BranchId(uuid::Uuid::nil()),
            Lang::En,
            now,
        )
        .await;
        assert_eq!(code(result), "LOGIN_TEMPORARILY_LOCKED");
    }

    #[tokio::test]
    async fn switch_branch_refuses_foreign_org_branch_even_with_access_to_all() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let foreign = db.ctx().await.unwrap();
        for owner in [&ctx, &foreign] {
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Филиал')")
                .bind(owner.branch_id)
                .bind(owner.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
        }
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(switch_branch(&ctx, &mut tx, foreign.branch_id).await),
            "BRANCH_ACCESS_DENIED"
        );
        let user = switch_branch(&ctx, &mut tx, ctx.branch_id).await.unwrap();
        assert_eq!((user.id, user.branch_id), (ctx.user_id, ctx.branch_id));
    }

    #[tokio::test]
    async fn logout_ends_own_session_and_audits() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let now = Timestamp::now();
        let session = sessions::open(&mut tx, ctx.user_id, ctx.org_id, None, None, now, now)
            .await
            .unwrap();
        ctx.session_id = Some(session.id);
        logout(&ctx, &mut tx).await.unwrap();
        tx.commit().await.unwrap();
        let left: (i64, String) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM auth_sessions), (SELECT action_type FROM audit_logs)",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(left, (0, "auth_logout".into()));
    }

    #[tokio::test]
    async fn audit_writes_event_without_entity() {
        let db = TestDb::new().await.unwrap();
        let user = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        audit(
            &mut tx,
            user.org_id,
            user.id,
            "Ада",
            AuditAction::AuthVerifyEmail,
            Some("203.0.113.7"),
            Some(serde_json::json!({ "email": "owner@example.com" })),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let row: (String, String, Option<String>, String, Option<uuid::Uuid>) = sqlx::query_as(
            "SELECT username, action_type, ip_address, data::text, entity_id FROM audit_logs",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            row,
            (
                "Ада".into(),
                "auth_verify_email".into(),
                Some("203.0.113.7".into()),
                r#"{"email": "owner@example.com"}"#.into(),
                None
            )
        );
    }
}
