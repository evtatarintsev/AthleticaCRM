//! Сеансы аккаунтов кабинета — браузеры и устройства (`ClientAppSessions`/`DbClientAppSessions`). Правила те же,
//! что у сеансов сотрудников ([`crate::auth::sessions`]): токены принимаются, пока существует запись сеанса;
//! завершение — удаление записи. Моменты — системное время (аргумент `now`), как у Kotlin.

use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccountId, ClientAppSessionId};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use uuid::Uuid;

/// Сколько после замены ещё принимается предыдущий токен обновления: гонка вкладок и повтор после обрыва связи.
const ROTATION_GRACE: SignedDuration = SignedDuration::from_secs(60);
/// Платформа сеанса веб-кабинета; мобильные приложения пишут её же, как в Kotlin.
const PLATFORM_WEB: &str = "WEB";
/// Предел длины сохраняемого `User-Agent` в символах.
const MAX_USER_AGENT_LENGTH: usize = 512;

/// Сеанс с действующим токеном обновления — `IssuedClientAppSession`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuedClientAppSession {
    /// Идентификатор сеанса — claim `sid` обоих токенов.
    pub id: ClientAppSessionId,
    /// Идентификатор действующего токена обновления — claim `jti`.
    pub refresh_jti: Uuid,
}

/// Открывает сеанс аккаунта [account_id] из браузера или приложения [user_agent] с адреса [ip] в момент [now];
/// заодно удаляет сеансы аккаунта без активности с момента [stale_before].
pub async fn open(
    tx: &mut PgConnection,
    account_id: ClientAppAccountId,
    user_agent: Option<&str>,
    ip: Option<&str>,
    now: Timestamp,
    stale_before: Timestamp,
) -> Result<IssuedClientAppSession, AppError> {
    sqlx::query("DELETE FROM client_app_sessions WHERE account_id = $1 AND last_seen_at < $2")
        .bind(account_id)
        .bind(stale_before.to_sqlx())
        .execute(&mut *tx)
        .await?;
    let session = IssuedClientAppSession {
        id: ClientAppSessionId::generate(),
        refresh_jti: Uuid::now_v7(),
    };
    let user_agent: Option<String> =
        user_agent.map(|it| it.chars().take(MAX_USER_AGENT_LENGTH).collect());
    sqlx::query(
        "INSERT INTO client_app_sessions (id, account_id, platform, user_agent, ip, created_at, last_seen_at, refresh_jti, rotated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $6, $7, $6)",
    )
    .bind(session.id)
    .bind(account_id)
    .bind(PLATFORM_WEB)
    .bind(user_agent)
    .bind(ip)
    .bind(now.to_sqlx())
    .bind(session.refresh_jti)
    .execute(tx)
    .await?;
    Ok(session)
}

/// Меняет токен обновления сеанса [id] аккаунта [account_id] по предъявленному [presented_jti] в момент [now];
/// известный [ip] запоминается. Повтор с предыдущим токеном в окне гонки возвращает текущий без новой ротации.
/// `None` — сеанса нет, аккаунт удалён или токен заменён раньше окна гонки; в последнем случае сеанс удаляется,
/// поэтому транзакцию вызывающего надо зафиксировать.
pub async fn rotate(
    tx: &mut PgConnection,
    id: ClientAppSessionId,
    account_id: ClientAppAccountId,
    presented_jti: Uuid,
    ip: Option<&str>,
    now: Timestamp,
) -> Result<Option<IssuedClientAppSession>, AppError> {
    let current: Option<(Uuid, Option<Uuid>, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT s.refresh_jti, s.prev_refresh_jti, s.rotated_at
         FROM client_app_sessions s
         JOIN client_app_accounts acc ON acc.id = s.account_id AND acc.deleted_at IS NULL
         WHERE s.id = $1 AND s.account_id = $2
         FOR UPDATE OF s",
    )
    .bind(id)
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((jti, prev_jti, rotated_at)) = current else {
        return Ok(None);
    };
    let previous = Some(presented_jti) == prev_jti;
    if presented_jti != jti
        && !(previous && now.duration_since(rotated_at.to_jiff()) <= ROTATION_GRACE)
    {
        sqlx::query("DELETE FROM client_app_sessions WHERE id = $1")
            .bind(id)
            .execute(tx)
            .await?;
        return Ok(None);
    }
    if previous {
        return Ok(Some(IssuedClientAppSession {
            id,
            refresh_jti: jti,
        }));
    }
    let session = IssuedClientAppSession {
        id,
        refresh_jti: Uuid::now_v7(),
    };
    sqlx::query(
        "UPDATE client_app_sessions
         SET prev_refresh_jti = refresh_jti, refresh_jti = $2, rotated_at = $3, last_seen_at = $3,
             ip = COALESCE(CAST($4 AS TEXT), ip)
         WHERE id = $1",
    )
    .bind(id)
    .bind(session.refresh_jti)
    .bind(now.to_sqlx())
    .bind(ip)
    .execute(tx)
    .await?;
    Ok(Some(session))
}

/// Завершает сеанс [id] аккаунта [account_id]; чужой или отсутствующий сеанс — не ошибка.
pub async fn delete(
    tx: &mut PgConnection,
    id: ClientAppSessionId,
    account_id: ClientAppAccountId,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM client_app_sessions WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Завершает все сеансы аккаунта [account_id], кроме сеанса [keep].
pub async fn delete_others(
    tx: &mut PgConnection,
    account_id: ClientAppAccountId,
    keep: ClientAppSessionId,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM client_app_sessions WHERE account_id = $1 AND id <> $2")
        .bind(account_id)
        .bind(keep)
        .execute(tx)
        .await?;
    Ok(())
}
