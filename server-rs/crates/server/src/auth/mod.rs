//! Аутентификация запросов (design.md, D11): контексты сотрудника и кабинета из токенов, выданных Kotlin,
//! загрузка сотрудника, блокировка и отзыв по таблицам сессий, хеши паролей — аналог `Application.kt`
//! (`install(Authentication)`), `routes/EmployeeContexts.kt` и `routes/ClientAppAuthRoutes.kt`.

pub mod api;
pub mod jwt;

/// Хеши паролей — `domain::passwords` (их пишут команды домена: смена пароля, выдача доступа).
pub use domain::passwords as password;

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Mutex, PoisonError};

use athletica_core::auth::{
    AuthResolver, BranchAccess, CONNECTED_ACCESS_IDS, ClientAccountCtx, ClientProfileCtx,
    EmployeeActor, EmployeeCtx, EmployeePermissions, EmployeeRole,
};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    AuthSessionId, BranchId, ClientAppAccountId, ClientAppSessionId, ClientId, EmployeeId, OrgId,
    UserId,
};
use athletica_core::lang::Lang;
use athletica_core::money::Currency;
use athletica_core::permissions::UserPermission;
use athletica_core::values::kotlin_trim;
use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

use domain::auth::AuthUser;

use crate::lang::lang_from_headers;
use crate::state::AppState;
use jwt::{CLAIM_SESSION_ID, CLAIM_TYPE, Claims, TYPE_ACCESS};

/// Срок жизни access-токена сотрудника и его cookie — `jwt.accessTokenTtlMinutes` (15 минут).
pub const ACCESS_TOKEN_TTL: SignedDuration = SignedDuration::from_mins(15);

/// Срок жизни refresh-токена сотрудника — `jwt.refreshTokenTtlDays` (30 дней): сессии старше по активности в
/// список сеансов не попадают.
pub const REFRESH_TOKEN_TTL: SignedDuration = SignedDuration::from_hours(30 * 24);

/// Срок жизни access-токена кабинета и его cookie — `clientApp.jwt.accessTokenTtlMinutes` (15 минут).
pub const CLIENT_ACCESS_TOKEN_TTL: SignedDuration = SignedDuration::from_mins(15);

/// Срок жизни refresh-токена кабинета, его cookie и неактивного сеанса — `clientApp.jwt.refreshTokenTtlDays`
/// (60 дней).
pub const CLIENT_REFRESH_TOKEN_TTL: SignedDuration = SignedDuration::from_hours(60 * 24);

/// Системное «сейчас» для сроков сессий и писем подтверждения — `JwtConfig.now()` и `Clock.System` в
/// `EmailVerifications`: бизнес-часы сюда не подставляются, как у Kotlin.
pub fn system_now() -> Timestamp {
    Timestamp::now()
}

impl AuthResolver for AppState {
    async fn employee(&self, parts: &Parts) -> Result<EmployeeCtx, AppError> {
        let token = jwt::employee_token(&parts.headers).ok_or(AppError::Unauthorized)?;
        let claims = self
            .jwt
            .employee_claims(&token)
            .ok_or(AppError::Unauthorized)?;
        let user_id = UserId(uuid_claim(&claims, "userId")?);
        let org_id = OrgId(uuid_claim(&claims, "orgId")?);
        let branch_id = BranchId(uuid_claim(&claims, "branchId")?);
        let employee_id = EmployeeId(uuid_claim(&claims, "employeeId")?);
        let session_id = AuthSessionId(uuid_claim(&claims, CLAIM_SESSION_ID)?);
        let username = string_claim(&claims, "username")?;

        let mut tx = self.db.begin().await?;
        let (currency, employee) = active_employee(
            &mut tx,
            org_id,
            employee_id,
            session_id,
            user_id,
            &self.presence,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;

        Ok(EmployeeCtx {
            lang: lang_from_headers(&parts.headers),
            org_id,
            currency,
            user_id,
            branch_id,
            username,
            client_ip: client_ip(parts),
            employee,
            session_id: Some(session_id),
        })
    }

    async fn client_account(&self, parts: &Parts) -> Result<ClientAccountCtx, AppError> {
        let token = jwt::client_token(&parts.headers).ok_or(AppError::Unauthorized)?;
        let claims = self
            .jwt
            .client_claims(&token)
            .ok_or(AppError::Unauthorized)?;
        let account_id = claims
            .get(jwt::CLAIM_ACCOUNT_ID)
            .and_then(Value::as_str)
            .and_then(kotlin_uuid)
            .map(ClientAppAccountId)
            .ok_or(AppError::Unauthorized)?;
        let session_id = claims
            .get(CLAIM_SESSION_ID)
            .and_then(Value::as_str)
            .and_then(kotlin_uuid)
            .map(ClientAppSessionId)
            .ok_or(AppError::Unauthorized)?;
        athletica_core::ensure!(
            claims.get(CLAIM_TYPE).and_then(Value::as_str) == Some(TYPE_ACCESS),
            AppError::Unauthorized
        );
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1 FROM client_app_sessions s
                JOIN client_app_accounts acc ON acc.id = s.account_id AND acc.deleted_at IS NULL
                WHERE s.id = $1 AND s.account_id = $2
            )",
        )
        .bind(session_id)
        .bind(account_id)
        .fetch_one(&self.db)
        .await?;
        athletica_core::ensure!(active, AppError::Unauthorized);
        Ok(ClientAccountCtx {
            account_id,
            session_id,
            lang: lang_from_headers(&parts.headers),
        })
    }
}

/// Сотрудник [employee_id] организации [org_id] с действующей сессией [session_id] пользователя [user_id]
/// и валюта организации — в порядке Kotlin `contextFromRequest`: нет сотрудника — [`AppError::SessionRevoked`],
/// заблокирован — [`AppError::EmployeeBlocked`], сессия завершена — [`AppError::SessionRevoked`]; затем
/// активность отмечается в [presence] моментом [now] и читается валюта (нет организации — `ORG_NOT_FOUND`).
async fn active_employee(
    conn: &mut PgConnection,
    org_id: OrgId,
    employee_id: EmployeeId,
    session_id: AuthSessionId,
    user_id: UserId,
    presence: &EmployeePresence,
    now: Timestamp,
) -> Result<(Currency, EmployeeActor), AppError> {
    let row = employee_row(conn, org_id, employee_id).await?;
    let row = athletica_core::ensure_some!(row, AppError::SessionRevoked);
    athletica_core::ensure!(!row.blocked, AppError::EmployeeBlocked);

    let session_active: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM auth_sessions WHERE id = $1 AND user_id = $2)",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?;
    athletica_core::ensure!(session_active, AppError::SessionRevoked);

    presence.touch(conn, employee_id, now).await?;
    let currency = domain::org::system_ctx(conn, org_id).await?.currency;
    Ok((currency, row.into_actor(employee_id)))
}

/// Строка сотрудника [employee_id] организации [org_id] по [`EMPLOYEE_SQL`]; `None` — нет такого.
async fn employee_row(
    conn: &mut PgConnection,
    org_id: OrgId,
    employee_id: EmployeeId,
) -> Result<Option<EmployeeRow>, AppError> {
    Ok(sqlx::query_as(EMPLOYEE_SQL)
        .bind(employee_id)
        .bind(org_id)
        .fetch_optional(conn)
        .await?)
}

/// Служебный контекст проверки пароля — `bootstrapContext` в `DbAuth`: сотрудник [user] (с правами и филиалами)
/// на языке [lang] с IP [client_ip], без сессии. По нему вход проверяет и перечисляет доступные филиалы.
pub async fn bootstrap_ctx(
    conn: &mut PgConnection,
    user: &AuthUser,
    lang: Lang,
    client_ip: Option<String>,
) -> Result<EmployeeCtx, AppError> {
    let currency = domain::org::system_ctx(conn, user.org_id).await?.currency;
    let row = employee_row(conn, user.org_id, user.employee_id).await?;
    let row = athletica_core::ensure_some!(
        row,
        "EMPLOYEE_NOT_FOUND",
        i18n::org::EMPLOYEE_NOT_FOUND.get(lang)
    );
    Ok(EmployeeCtx {
        lang,
        org_id: user.org_id,
        currency,
        user_id: user.id,
        branch_id: user.branch_id,
        username: user.username.clone(),
        client_ip,
        employee: row.into_actor(user.employee_id),
        session_id: None,
    })
}

/// Актор сотрудника [employee_id] организации [org_id], перечитанный из базы без проверок сессии — как
/// `employees.byId` в Kotlin, когда долгая операция перепроверяет права; нет сотрудника — `None`.
pub async fn employee_actor(
    conn: &mut PgConnection,
    org_id: OrgId,
    employee_id: EmployeeId,
) -> Result<Option<EmployeeActor>, AppError> {
    let row: Option<EmployeeRow> = sqlx::query_as(EMPLOYEE_SQL)
        .bind(employee_id)
        .bind(org_id)
        .fetch_optional(conn)
        .await?;
    Ok(row.map(|row| row.into_actor(employee_id)))
}

/// Сотрудник организации с ролями, правами, выдачами и отзывами и филиалами одним запросом — тот же
/// запрос, что `DbEmployees.BY_IDS_SQL`, с полями актора запроса.
const EMPLOYEE_SQL: &str = "
    SELECT
        e.name, e.is_owner, e.user_id IS NOT NULL AS has_login, e.blocked_at IS NOT NULL AS blocked,
        e.all_branches_access,
        (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'id', r.id,
                    'name', r.name,
                    'permissions', (SELECT COALESCE(jsonb_agg(rp.permission_key), '[]'::jsonb)
                                      FROM role_permissions rp
                                     WHERE rp.role_id = r.id))), '[]'::jsonb)
           FROM employee_roles er JOIN roles r ON r.id = er.role_id AND r.org_id = e.org_id
          WHERE er.employee_id = e.id) AS roles,
        (SELECT COALESCE(jsonb_agg(po.permission_key), '[]'::jsonb)
           FROM employee_permission_overrides po
          WHERE po.employee_id = e.id AND po.is_granted) AS granted,
        (SELECT COALESCE(jsonb_agg(po.permission_key), '[]'::jsonb)
           FROM employee_permission_overrides po
          WHERE po.employee_id = e.id AND NOT po.is_granted) AS revoked,
        (SELECT COALESCE(jsonb_agg(eb.branch_id), '[]'::jsonb)
           FROM employee_branches eb
          WHERE eb.employee_id = e.id) AS branch_ids
    FROM employees e
    WHERE e.id = $1 AND e.org_id = $2
";

/// Строка [`EMPLOYEE_SQL`].
#[derive(sqlx::FromRow)]
struct EmployeeRow {
    /// Имя сотрудника.
    name: String,
    /// Владелец организации.
    is_owner: bool,
    /// У сотрудника есть логин.
    has_login: bool,
    /// Сотрудник заблокирован.
    blocked: bool,
    /// Доступ ко всем филиалам.
    all_branches_access: bool,
    /// Роли с правами.
    roles: Json<Vec<RoleRow>>,
    /// Персонально выданные права.
    granted: Json<HashSet<UserPermission>>,
    /// Персонально отозванные права.
    revoked: Json<HashSet<UserPermission>>,
    /// Доступные филиалы при выборочном доступе.
    branch_ids: Json<Vec<BranchId>>,
}

/// Роль в JSON-агрегате [`EMPLOYEE_SQL`].
#[derive(Deserialize)]
struct RoleRow {
    /// Идентификатор роли.
    id: Uuid,
    /// Название роли.
    name: String,
    /// Права роли.
    permissions: Vec<UserPermission>,
}

impl EmployeeRow {
    /// Актор запроса — сотрудник [id] из строки.
    fn into_actor(self, id: EmployeeId) -> EmployeeActor {
        EmployeeActor {
            id,
            name: self.name,
            is_owner: self.is_owner,
            is_active: self.has_login && !self.blocked,
            permissions: EmployeePermissions {
                roles: self
                    .roles
                    .0
                    .into_iter()
                    .map(|role| EmployeeRole {
                        id: role.id,
                        name: role.name,
                        permissions: role.permissions,
                    })
                    .collect(),
                granted: self.granted.0,
                revoked: self.revoked.0,
            },
            available_branches: if self.all_branches_access {
                BranchAccess::All
            } else {
                BranchAccess::Selected(self.branch_ids.0)
            },
        }
    }
}

/// Учёт последней активности сотрудников: `employees.last_seen_at` пишется не чаще раза в минуту на
/// сотрудника, момент последней записи — в памяти процесса (design.md, D18).
#[derive(Default)]
pub struct EmployeePresence {
    /// Момент последней записи по сотруднику.
    last_written: Mutex<HashMap<EmployeeId, Timestamp>>,
}

impl EmployeePresence {
    /// Минимальный интервал между записями активности одного сотрудника.
    const THROTTLE: SignedDuration = SignedDuration::from_mins(1);

    /// Отмечает активность сотрудника [employee_id] в момент [now], если с прошлой записи прошла минута.
    pub async fn touch(
        &self,
        conn: &mut PgConnection,
        employee_id: EmployeeId,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let previous = self.written(|map| map.get(&employee_id).copied());
        if previous.is_some_and(|previous| previous > now - Self::THROTTLE) {
            return Ok(());
        }
        sqlx::query("UPDATE employees SET last_seen_at = $1 WHERE id = $2")
            .bind(now.to_sqlx())
            .bind(employee_id)
            .execute(conn)
            .await?;
        self.written(|map| map.insert(employee_id, now));
        Ok(())
    }

    /// Результат [action] над картой моментов записи под блокировкой.
    fn written<T>(&self, action: impl FnOnce(&mut HashMap<EmployeeId, Timestamp>) -> T) -> T {
        action(
            &mut self
                .last_written
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }
}

/// Контекст профиля клиента [client_id] организации [org_id] для аккаунта [account] — аналог
/// `ClientProfileContexts.profile`. Нет подключённого доступа — `CLIENT_NOT_FOUND`, одинаково для чужого
/// и несуществующего клиента.
pub async fn client_profile(
    conn: &mut PgConnection,
    account: &ClientAccountCtx,
    org_id: OrgId,
    client_id: ClientId,
) -> Result<ClientProfileCtx, AppError> {
    let currency: Option<String> = sqlx::query_scalar(&format!(
        "SELECT currency FROM organizations WHERE id = $2 AND EXISTS ({CONNECTED_ACCESS_IDS})"
    ))
    .bind(account.account_id)
    .bind(org_id)
    .bind(client_id)
    .fetch_optional(conn)
    .await?;
    let currency = athletica_core::ensure_some!(
        currency,
        "CLIENT_NOT_FOUND",
        i18n::clientapp::CLIENT_NOT_FOUND.get(account.lang)
    );
    Ok(ClientProfileCtx {
        account_id: account.account_id,
        session_id: account.session_id,
        org_id,
        client_id,
        currency: Currency::from_code(kotlin_trim(&currency))?,
        lang: account.lang,
    })
}

/// IP клиента: последний адрес `X-Forwarded-For` — его дописывает наш nginx, а начало заголовка клиент может
/// подделать; без заголовка — адрес соединения.
pub fn client_ip(parts: &Parts) -> Option<String> {
    parts
        .headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit(',').next())
        .map(kotlin_trim)
        .filter(|ip| !ip.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(addr)| addr.ip().to_string())
        })
}

/// UUID в формате Kotlin `Uuid.parse`: 36 символов с дефисами или 32 шестнадцатеричных, без скобок и `urn:`.
pub(crate) fn kotlin_uuid(value: &str) -> Option<Uuid> {
    matches!(value.len(), 32 | 36)
        .then(|| Uuid::try_parse(value).ok())
        .flatten()
}

/// UUID из claim [name] токена сотрудника. Claim пройденного проверку токена отсутствует или не UUID —
/// у Kotlin исключение и 500, так же и здесь: такой токен выдать мог только сервер с ошибкой.
pub(crate) fn uuid_claim(claims: &Claims, name: &str) -> Result<Uuid, AppError> {
    let value = string_claim(claims, name)?;
    kotlin_uuid(&value).ok_or_else(|| anyhow::anyhow!("claim {name} is not a UUID").into())
}

/// Строковый claim [name] токена сотрудника; нет — 500, как у Kotlin.
fn string_claim(claims: &Claims, name: &str) -> Result<String, AppError> {
    claims
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| anyhow::anyhow!("claim {name} is missing").into())
}
