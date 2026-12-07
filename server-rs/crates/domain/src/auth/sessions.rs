//! Серверные сессии входа — аналог `AuthSessions`/`DbAuthSessions`. Токены доступа и обновления принадлежат
//! сессии и принимаются, только пока она существует; завершение сессии — удаление её записи.

use athletica_core::errors::AppError;
use athletica_core::ids::{AuthSessionId, OrgId, UserId};
use athletica_core::lang::Lang;
use i18n::org::AUTH_SESSION_NOT_FOUND;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use uuid::Uuid;

/// Сколько после замены ещё принимается предыдущий токен обновления: гонка вкладок и повтор после обрыва связи.
const ROTATION_GRACE: SignedDuration = SignedDuration::from_secs(60);

/// Предел длины сохраняемого User-Agent в символах.
const MAX_USER_AGENT_LENGTH: usize = 512;

/// Сессия с действующим токеном обновления — `IssuedSession`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuedSession {
    /// Идентификатор сессии — claim `sid` обоих токенов.
    pub id: AuthSessionId,
    /// Идентификатор действующего токена обновления — claim `jti`.
    pub refresh_jti: Uuid,
}

/// Открывает новую сессию пользователя [user_id] организации [org_id] с клиента [user_agent] и [ip] в момент
/// [now]; заодно удаляет сессии этого пользователя без активности с момента [stale_before] (`new`).
pub async fn open(
    tx: &mut PgConnection,
    user_id: UserId,
    org_id: OrgId,
    user_agent: Option<&str>,
    ip: Option<&str>,
    now: Timestamp,
    stale_before: Timestamp,
) -> Result<IssuedSession, AppError> {
    sqlx::query("DELETE FROM auth_sessions WHERE user_id = $1 AND last_seen_at < $2")
        .bind(user_id)
        .bind(stale_before.to_sqlx())
        .execute(&mut *tx)
        .await?;
    let session = IssuedSession {
        id: AuthSessionId::generate(),
        refresh_jti: Uuid::now_v7(),
    };
    let user_agent: Option<String> =
        user_agent.map(|it| it.chars().take(MAX_USER_AGENT_LENGTH).collect());
    sqlx::query(
        "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, user_agent, ip, refresh_jti, rotated_at)
         VALUES ($1, $2, $3, $4, $4, $5, $6, $7, $4)",
    )
    .bind(session.id)
    .bind(user_id)
    .bind(org_id)
    .bind(now.to_sqlx())
    .bind(user_agent)
    .bind(ip)
    .bind(session.refresh_jti)
    .execute(tx)
    .await?;
    Ok(session)
}

/// Меняет токен обновления сессии [id] по предъявленному [presented_jti] в момент [now], запоминает IP [ip]
/// (`rotate`). `None` — сессии нет или токен устарел вне окна гонки: в последнем случае сессия удаляется,
/// поэтому транзакцию вызывающего надо зафиксировать.
pub async fn rotate(
    tx: &mut PgConnection,
    id: AuthSessionId,
    presented_jti: Uuid,
    ip: Option<&str>,
    now: Timestamp,
) -> Result<Option<IssuedSession>, AppError> {
    let current: Option<(Uuid, Option<Uuid>, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT refresh_jti, prev_refresh_jti, rotated_at FROM auth_sessions WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((jti, prev_jti, rotated_at)) = current else {
        return Ok(None);
    };
    let accepted = presented_jti == jti
        || (Some(presented_jti) == prev_jti
            && now.duration_since(rotated_at.to_jiff()) <= ROTATION_GRACE);
    if !accepted {
        sqlx::query("DELETE FROM auth_sessions WHERE id = $1")
            .bind(id)
            .execute(tx)
            .await?;
        return Ok(None);
    }
    replace_jti(tx, id, now, ip).await
}

/// Выпускает новый токен обновления действующей сессии [id] без предъявления прежнего (смена филиала);
/// сессии нет — [`AppError::SessionRevoked`] (`reissue`).
pub async fn reissue(
    tx: &mut PgConnection,
    id: AuthSessionId,
    now: Timestamp,
) -> Result<IssuedSession, AppError> {
    replace_jti(tx, id, now, None)
        .await?
        .ok_or(AppError::SessionRevoked)
}

/// Завершает сессию [id] пользователя [user_id]; чужая или несуществующая — `AUTH_SESSION_NOT_FOUND` на языке
/// [lang] (`delete`).
pub async fn delete(
    tx: &mut PgConnection,
    id: AuthSessionId,
    user_id: UserId,
    lang: Lang,
) -> Result<(), AppError> {
    let deleted = sqlx::query("DELETE FROM auth_sessions WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user_id)
        .execute(tx)
        .await?
        .rows_affected();
    athletica_core::ensure!(
        deleted == 1,
        "AUTH_SESSION_NOT_FOUND",
        AUTH_SESSION_NOT_FOUND.get(lang)
    );
    Ok(())
}

/// Завершает все сессии пользователя [user_id], кроме [keep]; при `None` — все (`deleteOthers`).
pub async fn delete_others(
    tx: &mut PgConnection,
    user_id: UserId,
    keep: Option<AuthSessionId>,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM auth_sessions WHERE user_id = $1 AND ($2::uuid IS NULL OR id <> $2)")
        .bind(user_id)
        .bind(keep)
        .execute(tx)
        .await?;
    Ok(())
}

/// Выпускает новый токен обновления сессии [id] в момент [now]: прежний становится предыдущим, IP обновляется
/// на [ip], если он известен. `None` — сессии нет.
async fn replace_jti(
    tx: &mut PgConnection,
    id: AuthSessionId,
    now: Timestamp,
    ip: Option<&str>,
) -> Result<Option<IssuedSession>, AppError> {
    let session = IssuedSession {
        id,
        refresh_jti: Uuid::now_v7(),
    };
    let updated = sqlx::query(
        "UPDATE auth_sessions
         SET prev_refresh_jti = refresh_jti,
             refresh_jti      = $2,
             rotated_at       = $3,
             last_seen_at     = $3,
             ip               = COALESCE(CAST($4 AS TEXT), ip)
         WHERE id = $1",
    )
    .bind(id)
    .bind(session.refresh_jti)
    .bind(now.to_sqlx())
    .bind(ip)
    .execute(tx)
    .await?
    .rows_affected();
    Ok((updated == 1).then_some(session))
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    async fn user(db: &TestDb) -> (UserId, OrgId) {
        let ctx = db.ctx().await.unwrap();
        (ctx.user_id, ctx.org_id)
    }

    async fn opened(db: &TestDb, user: (UserId, OrgId), now: Timestamp) -> IssuedSession {
        let mut tx = db.pool.begin().await.unwrap();
        let session = open(
            &mut tx,
            user.0,
            user.1,
            Some("UA"),
            Some("10.0.0.1"),
            now,
            now - SignedDuration::from_hours(720),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        session
    }

    async fn rotated(
        db: &TestDb,
        id: AuthSessionId,
        jti: Uuid,
        now: Timestamp,
    ) -> Option<IssuedSession> {
        let mut tx = db.pool.begin().await.unwrap();
        let result = rotate(&mut tx, id, jti, Some("10.0.0.2"), now)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        result
    }

    async fn count(db: &TestDb) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions")
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn rotation_by_current_token_keeps_session_and_ip() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let session = opened(&db, user(&db).await, now).await;
        let next = rotated(&db, session.id, session.refresh_jti, now)
            .await
            .unwrap();
        assert_eq!(next.id, session.id);
        assert_ne!(next.refresh_jti, session.refresh_jti);
        let ip: String = sqlx::query_scalar("SELECT ip FROM auth_sessions")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(ip, "10.0.0.2");
    }

    #[tokio::test]
    async fn previous_token_works_within_grace_then_ends_session() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let session = opened(&db, user(&db).await, now).await;
        rotated(&db, session.id, session.refresh_jti, now)
            .await
            .unwrap();
        let in_grace = now + SignedDuration::from_secs(30);
        assert!(
            rotated(&db, session.id, session.refresh_jti, in_grace)
                .await
                .is_some()
        );
        let late = now + SignedDuration::from_secs(120);
        assert!(
            rotated(&db, session.id, session.refresh_jti, late)
                .await
                .is_none()
        );
        assert_eq!(count(&db).await, 0, "устаревший токен завершает сессию");
    }

    #[tokio::test]
    async fn unknown_token_ends_session_and_missing_session_is_none() {
        let db = TestDb::new().await.unwrap();
        let now = Timestamp::now();
        let session = opened(&db, user(&db).await, now).await;
        assert!(
            rotated(&db, session.id, Uuid::now_v7(), now)
                .await
                .is_none()
        );
        assert_eq!(count(&db).await, 0);
        assert!(
            rotated(&db, session.id, session.refresh_jti, now)
                .await
                .is_none()
        );
        let mut tx = db.pool.begin().await.unwrap();
        assert!(matches!(
            reissue(&mut tx, session.id, now).await,
            Err(AppError::SessionRevoked)
        ));
    }

    #[tokio::test]
    async fn open_removes_only_own_stale_sessions_and_truncates_user_agent() {
        let db = TestDb::new().await.unwrap();
        let (me, other) = (user(&db).await, user(&db).await);
        let long_ago = Timestamp::now() - SignedDuration::from_hours(24 * 40);
        opened(&db, me, long_ago).await;
        opened(&db, other, long_ago).await;
        let now = Timestamp::now();
        let mut tx = db.pool.begin().await.unwrap();
        let agent = "я".repeat(600);
        open(
            &mut tx,
            me.0,
            me.1,
            Some(&agent),
            None,
            now,
            now - SignedDuration::from_hours(720),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let rows: Vec<(UserId, i32)> = sqlx::query_as(
            "SELECT user_id, char_length(user_agent) FROM auth_sessions ORDER BY created_at",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap();
        assert_eq!(rows, vec![(other.0, 2), (me.0, 512)]);
    }

    #[tokio::test]
    async fn foreign_session_cannot_be_deleted_and_delete_others_keeps_one() {
        let db = TestDb::new().await.unwrap();
        let (me, other) = (user(&db).await, user(&db).await);
        let now = Timestamp::now();
        let (a, b) = (opened(&db, me, now).await, opened(&db, me, now).await);
        let foreign = opened(&db, other, now).await;
        let mut tx = db.pool.begin().await.unwrap();
        let err = delete(&mut tx, foreign.id, me.0, Lang::En)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "AUTH_SESSION_NOT_FOUND: Session not found");
        delete_others(&mut tx, me.0, Some(a.id)).await.unwrap();
        tx.commit().await.unwrap();
        let left: Vec<AuthSessionId> =
            sqlx::query_scalar("SELECT id FROM auth_sessions ORDER BY id")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        let mut expected = vec![a.id, foreign.id];
        expected.sort_by_key(|it| it.0);
        assert_eq!(left, expected);
        assert!(!left.contains(&b.id));
    }
}
