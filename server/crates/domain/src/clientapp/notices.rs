//! «Не придём» из кабинета — аналог `DbClientAppAbsenceNotices`: клиент профиля заранее сообщает, что пропустит
//! занятие. Действующее предупреждение — одно на клиента в занятии (`client_app_absence_notices`), отмена
//! проставляет `cancelled_at` и оставляет строку в истории. Отметку посещения и списания предупреждение не трогает.

use athletica_core::auth::{CONNECTED_ACCESS_IDS, ClientProfileCtx, IN_SESSION};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccessId, SessionId};
use i18n::attendance::SESSION_NOT_FOUND;
use i18n::clientapp::{CLIENT_APP_ABSENCE_NOTICE_CLOSED, CLIENT_NOT_FOUND};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Предупреждает в момент [now], что клиент профиля [profile] не придёт на занятие [session_id]; повтор ничего не
/// меняет. Нет подключённого доступа — `CLIENT_NOT_FOUND`; клиент не числится на занятии — `SESSION_NOT_FOUND`;
/// занятие не запланировано или уже началось — `CLIENT_APP_ABSENCE_NOTICE_CLOSED`.
pub async fn notify(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
    session_id: SessionId,
    now: Timestamp,
) -> Result<(), AppError> {
    let access_id = open_session_access(profile, tx, session_id, now).await?;
    sqlx::query(
        "INSERT INTO client_app_absence_notices (session_id, client_id, access_id, created_at)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (session_id, client_id) WHERE cancelled_at IS NULL DO NOTHING",
    )
    .bind(session_id)
    .bind(profile.client_id)
    .bind(access_id)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}

/// Отменяет предупреждение клиента профиля [profile] о занятии [session_id] в момент [now]; ошибки — как у
/// [`notify`].
pub async fn cancel(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
    session_id: SessionId,
    now: Timestamp,
) -> Result<(), AppError> {
    open_session_access(profile, tx, session_id, now).await?;
    sqlx::query(
        "UPDATE client_app_absence_notices SET cancelled_at = $1
         WHERE session_id = $2 AND client_id = $3 AND cancelled_at IS NULL",
    )
    .bind(now.to_sqlx())
    .bind(session_id)
    .bind(profile.client_id)
    .execute(tx)
    .await?;
    Ok(())
}

/// Подключённый доступ профиля [profile], если клиент числится на запланированном и ещё не начавшемся к [now]
/// занятии [session_id]; иначе — ошибка из [`notify`].
async fn open_session_access(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
    session_id: SessionId,
    now: Timestamp,
) -> Result<ClientAppAccessId, AppError> {
    let access: Option<ClientAppAccessId> =
        sqlx::query_scalar(&format!("{CONNECTED_ACCESS_IDS} LIMIT 1"))
            .bind(profile.account_id)
            .bind(profile.org_id)
            .bind(profile.client_id)
            .fetch_optional(&mut *tx)
            .await?;
    let access = athletica_core::ensure_some!(
        access,
        "CLIENT_NOT_FOUND",
        CLIENT_NOT_FOUND.get(profile.lang)
    );
    let open: Option<bool> = sqlx::query_scalar(&format!(
        "SELECT s.status = 'scheduled' AND (s.date + s.start_time) AT TIME ZONE o.timezone > $4 AS open
         FROM sessions s JOIN organizations o ON o.id = s.org_id
         WHERE s.id = $1 AND s.org_id = $2 AND {IN_SESSION}"
    ))
    .bind(session_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(now.to_sqlx())
    .fetch_optional(tx)
    .await?;
    let open = athletica_core::ensure_some!(
        open,
        "SESSION_NOT_FOUND",
        SESSION_NOT_FOUND.get(profile.lang)
    );
    athletica_core::ensure!(
        open,
        "CLIENT_APP_ABSENCE_NOTICE_CLOSED",
        CLIENT_APP_ABSENCE_NOTICE_CLOSED.get(profile.lang)
    );
    Ok(access)
}
