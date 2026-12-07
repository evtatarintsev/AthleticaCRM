//! Сотрудники для раздела «Сотрудники» и сеансы входа — аналог `read/employees` (`DbEmployeeListView`,
//! `DbEmployeeDetailView`) и `read/auth` (`DbSessionListView`, `userAgentInfo`).

use api::generated::models::{
    DevicePlatform, EmployeeAccessStatus, EmployeeDetailResponse, EmployeeListItem,
    EmployeeListResponse, EmployeeRole, SessionItem, SessionListResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{AuthSessionId, BranchId, EmployeeId, UploadId};
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use i18n::org::{EMPLOYEE_NOT_FOUND, EMPLOYEES_MANAGE_DENIED};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;

/// Колонки `status` и `online` выборки из `employees e` на момент `$now`: статус — из `blocked_at`, `user_id`
/// и `last_seen_at`, «в сети» — активность за 5 минут (`DbEmployeeListView.ACCESS_COLUMNS`).
macro_rules! access_columns {
    ($now:literal) => {
        concat!(
            "CASE
                WHEN (e.blocked_at IS NOT NULL) THEN 'BLOCKED'
                WHEN (e.user_id IS NULL) THEN 'NO_ACCESS'
                WHEN e.last_seen_at IS NULL THEN 'INVITED'
                ELSE 'ACTIVE'
            END AS status,
            ((e.user_id IS NOT NULL AND e.blocked_at IS NULL) AND e.last_seen_at IS NOT NULL
                AND e.last_seen_at > CAST(",
            $now,
            " AS TIMESTAMPTZ) - INTERVAL '5 minutes') AS online,"
        )
    };
}

/// Роли сотрудника `e` по названию — JSON-массив `{id, name}`.
const ROLES_COLUMN: &str = "(SELECT COALESCE(jsonb_agg(jsonb_build_object('id', r.id, 'name', r.name) ORDER BY r.name), '[]'::jsonb)
       FROM employee_roles er JOIN roles r ON r.id = er.role_id AND r.org_id = e.org_id
      WHERE er.employee_id = e.id) AS roles";

/// Поля строки сотрудника, общие для списка и карточки.
#[derive(sqlx::FromRow)]
struct EmployeeRow {
    /// Идентификатор.
    id: EmployeeId,
    /// Имя.
    name: String,
    /// Аватар.
    avatar_id: Option<UploadId>,
    /// Владелец.
    is_owner: bool,
    /// Момент найма.
    joined_at: jiff_sqlx::Timestamp,
    /// Последняя активность.
    last_seen_at: Option<jiff_sqlx::Timestamp>,
    /// Телефон.
    phone_no: Option<String>,
    /// Email.
    email: Option<String>,
    /// Статус доступа.
    status: String,
    /// В сети.
    online: bool,
    /// Роли.
    roles: Json<Vec<EmployeeRole>>,
}

impl EmployeeRow {
    /// Элемент списка.
    fn into_item(self) -> Result<EmployeeListItem, AppError> {
        Ok(EmployeeListItem {
            id: self.id,
            name: self.name,
            avatar_id: self.avatar_id,
            is_owner: self.is_owner,
            status: access_status(&self.status)?,
            last_seen_at: self.last_seen_at.map(|at| Instant(at.to_jiff())),
            online: self.online,
            joined_at: Instant(self.joined_at.to_jiff()),
            roles: self.roles.0,
            phone_no: self.phone_no,
            email: self.email,
        })
    }
}

/// Статус доступа из колонки `status`.
fn access_status(status: &str) -> Result<EmployeeAccessStatus, AppError> {
    Ok(match status {
        "BLOCKED" => EmployeeAccessStatus::Blocked,
        "NO_ACCESS" => EmployeeAccessStatus::NoAccess,
        "INVITED" => EmployeeAccessStatus::Invited,
        "ACTIVE" => EmployeeAccessStatus::Active,
        other => return Err(anyhow::anyhow!("статус сотрудника {other}").into()),
    })
}

/// Все сотрудники организации [ctx] на момент [now]: сначала владелец, затем по имени.
pub async fn employee_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<EmployeeListResponse, AppError> {
    let sql = format!(
        "SELECT e.id, e.name, e.avatar_id, e.is_owner, e.joined_at, e.last_seen_at, e.phone_no, e.email,
            {} {ROLES_COLUMN}
         FROM employees e
         WHERE e.org_id = $1
         ORDER BY e.is_owner DESC, e.name",
        access_columns!("$2")
    );
    let rows: Vec<EmployeeRow> = sqlx::query_as(&sql)
        .bind(ctx.org_id)
        .bind(now.to_sqlx())
        .fetch_all(conn)
        .await?;
    let employees = rows
        .into_iter()
        .map(EmployeeRow::into_item)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EmployeeListResponse {
        total: employees.len() as i32,
        employees,
    })
}

/// Строка карточки сотрудника.
#[derive(sqlx::FromRow)]
struct DetailRow {
    /// Общие поля.
    #[sqlx(flatten)]
    employee: EmployeeRow,
    /// Доступ ко всем филиалам.
    all_branches_access: bool,
    /// Персональные выдачи.
    granted: Json<Vec<UserPermission>>,
    /// Персональные отзывы.
    revoked: Json<Vec<UserPermission>>,
    /// Выбранные филиалы.
    branch_ids: Json<Vec<BranchId>>,
}

/// Карточка сотрудника [id] организации [ctx] на момент [now]; `EMPLOYEE_NOT_FOUND`, если его нет.
pub async fn employee_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: EmployeeId,
    now: Timestamp,
) -> Result<EmployeeDetailResponse, AppError> {
    let sql = format!(
        "SELECT e.id, e.name, e.avatar_id, e.is_owner, e.joined_at, e.last_seen_at,
            {}
            e.phone_no, e.email, e.all_branches_access, {ROLES_COLUMN},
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
         WHERE e.id = $1 AND e.org_id = $3",
        access_columns!("$2")
    );
    let row: Option<DetailRow> = sqlx::query_as(&sql)
        .bind(id)
        .bind(now.to_sqlx())
        .bind(ctx.org_id)
        .fetch_optional(conn)
        .await?;
    let row =
        athletica_core::ensure_some!(row, "EMPLOYEE_NOT_FOUND", EMPLOYEE_NOT_FOUND.get(ctx.lang));
    let item = row.employee.into_item()?;
    Ok(EmployeeDetailResponse {
        id: item.id,
        name: item.name,
        avatar_id: item.avatar_id,
        is_owner: item.is_owner,
        status: item.status,
        last_seen_at: item.last_seen_at,
        online: item.online,
        joined_at: item.joined_at,
        roles: item.roles,
        phone_no: item.phone_no,
        email: item.email,
        granted_permissions: row.granted.0,
        revoked_permissions: row.revoked.0,
        all_branches_access: row.all_branches_access,
        branch_ids: if row.all_branches_access {
            Vec::new()
        } else {
            row.branch_ids.0
        },
    })
}

/// Строка сеанса; без сеансов — одна строка из `NULL` (сотрудник есть).
type SessionRow = (
    Option<AuthSessionId>,
    Option<String>,
    Option<String>,
    Option<jiff_sqlx::Timestamp>,
    Option<jiff_sqlx::Timestamp>,
);

/// Сеансы сотрудника [employee_id] с активностью после [since], от недавних к давним; сеанс запроса [ctx]
/// отмечен текущим. Чужие сеансы видит только владелец (`PERMISSION_DENIED`); нет сотрудника —
/// `EMPLOYEE_NOT_FOUND`.
pub async fn sessions(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    employee_id: EmployeeId,
    since: Timestamp,
) -> Result<SessionListResponse, AppError> {
    if employee_id != ctx.employee.id {
        athletica_core::ensure!(
            ctx.employee.is_owner,
            "PERMISSION_DENIED",
            EMPLOYEES_MANAGE_DENIED.get(ctx.lang)
        );
    }
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT s.id, s.user_agent, s.ip, s.created_at, s.last_seen_at
         FROM employees e
         LEFT JOIN auth_sessions s
                ON s.user_id = e.user_id AND s.org_id = e.org_id AND s.last_seen_at > $3
         WHERE e.id = $1 AND e.org_id = $2
         ORDER BY s.last_seen_at DESC",
    )
    .bind(employee_id)
    .bind(ctx.org_id)
    .bind(since.to_sqlx())
    .fetch_all(conn)
    .await?;
    athletica_core::ensure!(
        !rows.is_empty(),
        "EMPLOYEE_NOT_FOUND",
        EMPLOYEE_NOT_FOUND.get(ctx.lang)
    );
    let items = rows
        .into_iter()
        .filter_map(|(id, user_agent, ip, created_at, last_seen_at)| {
            let (id, created_at, last_seen_at) = (id?, created_at?, last_seen_at?);
            let device = user_agent_info(user_agent.as_deref().unwrap_or_default());
            Some(SessionItem {
                id,
                browser: device.browser,
                os: device.os.map(str::to_owned),
                platform: device.platform,
                ip,
                created_at: Instant(created_at.to_jiff()),
                last_seen_at: Instant(last_seen_at.to_jiff()),
                current: ctx.session_id == Some(id),
            })
        })
        .collect();
    Ok(SessionListResponse { items })
}

/// Устройство сеанса, выведенное из User-Agent.
#[derive(Debug, PartialEq, Eq)]
pub struct UserAgentInfo {
    /// Браузер с мажорной версией; `None`, если не распознан.
    pub browser: Option<String>,
    /// Операционная система; `None`, если не распознана.
    pub os: Option<&'static str>,
    /// Платформа для иконки.
    pub platform: DevicePlatform,
}

/// Браузеры в порядке проверки (производные от Chrome раньше Chrome, Chrome раньше Safari) с префиксами
/// перед `/версия` — регулярные выражения `BROWSERS` Kotlin без Safari, который разбирается отдельно.
const BROWSERS: [(&str, &[&str]); 5] = [
    ("Edge", &["Edge", "EdgA", "EdgiOS", "Edg"]),
    ("Opera", &["OPR", "Opera"]),
    ("Yandex Browser", &["YaBrowser"]),
    ("Firefox", &["Firefox", "FxiOS"]),
    ("Chrome", &["Chrome", "CriOS"]),
];

/// Разбирает [user_agent] в браузер и ОС для подписи сеанса — `userAgentInfo`. Разбор приблизительный:
/// нераспознанное значение — `None`, а не ошибка.
pub fn user_agent_info(user_agent: &str) -> UserAgentInfo {
    let has = |needle: &str| user_agent.contains(needle);
    let (os, platform) = if has("iPhone") || has("iPad") {
        (Some("iOS"), DevicePlatform::Ios)
    } else if has("Android") {
        (Some("Android"), DevicePlatform::Android)
    } else if has("Windows") {
        (Some("Windows"), DevicePlatform::Windows)
    } else if has("Macintosh") {
        (Some("macOS"), DevicePlatform::Macos)
    } else if has("Linux") || has("CrOS") {
        (Some("Linux"), DevicePlatform::Linux)
    } else {
        (None, DevicePlatform::Other)
    };
    let browser = BROWSERS
        .iter()
        .find_map(|(name, prefixes)| {
            first_match(user_agent, |rest| {
                prefixes
                    .iter()
                    .find_map(|prefix| major_version(rest.strip_prefix(prefix)?))
            })
            .map(|version| format!("{name} {version}"))
        })
        .or_else(|| first_match(user_agent, safari_version).map(|v| format!("Safari {v}")));
    UserAgentInfo {
        browser,
        os,
        platform,
    }
}

/// Первое слева совпадение [matcher] среди суффиксов [text] — поиск `Regex.find`.
fn first_match<'a>(text: &'a str, matcher: impl Fn(&'a str) -> Option<&'a str>) -> Option<&'a str> {
    text.char_indices().find_map(|(i, _)| matcher(&text[i..]))
}

/// Цифры версии после `/` в начале [rest] (`/(\d+)`).
fn major_version(rest: &str) -> Option<&str> {
    let rest = rest.strip_prefix('/')?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| &rest[..digits])
}

/// Версия Safari в начале [rest]: `Version/(\d+)[\d.]* (?:Mobile/\S+ )?Safari/`.
fn safari_version(rest: &str) -> Option<&str> {
    let version = major_version(rest.strip_prefix("Version")?)?;
    let after = &rest["Version/".len() + version.len()..];
    let after = after
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
        .strip_prefix(' ')?;
    if after.starts_with("Safari/") {
        return Some(version);
    }
    let mobile = after.strip_prefix("Mobile/")?;
    let token_len = mobile.len() - mobile.trim_start_matches(|c: char| !is_java_space(c)).len();
    let tail = mobile[token_len..].strip_prefix(' ')?;
    (token_len > 0 && tail.starts_with("Safari/")).then_some(version)
}

/// Пробельный символ `\s` регулярных выражений Java.
fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;
    use jiff::SignedDuration;

    #[test]
    fn user_agents_like_kotlin() {
        let cases = [
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
                Some("Chrome 124"),
                Some("macOS"),
                DevicePlatform::Macos,
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36 Edg/124.0.2478.67",
                Some("Edge 124"),
                Some("Windows"),
                DevicePlatform::Windows,
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1",
                Some("Safari 17"),
                Some("iOS"),
                DevicePlatform::Ios,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_4) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4.1 Safari/605.1.15",
                Some("Safari 17"),
                Some("macOS"),
                DevicePlatform::Macos,
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0",
                Some("Firefox 125"),
                Some("Linux"),
                DevicePlatform::Linux,
            ),
            (
                "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 YaBrowser/24.4.0 Mobile Safari/537.36",
                Some("Yandex Browser 24"),
                Some("Android"),
                DevicePlatform::Android,
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/124.0 Safari/537.36 OPR/109.0",
                Some("Opera 109"),
                Some("Windows"),
                DevicePlatform::Windows,
            ),
            ("curl/8.4.0", None, None, DevicePlatform::Other),
            ("", None, None, DevicePlatform::Other),
            ("Version/17 Safari", None, None, DevicePlatform::Other),
        ];
        for (ua, browser, os, platform) in cases {
            assert_eq!(
                user_agent_info(ua),
                UserAgentInfo {
                    browser: browser.map(str::to_owned),
                    os,
                    platform
                },
                "{ua}"
            );
        }
    }

    /// Сотрудник организации [ctx] без логина.
    async fn insert_employee(db: &TestDb, ctx: &EmployeeCtx, name: &str) -> EmployeeId {
        let id = EmployeeId::generate();
        sqlx::query("INSERT INTO employees (id, org_id, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(ctx.org_id)
            .bind(name)
            .execute(&db.pool)
            .await
            .unwrap();
        id
    }

    #[tokio::test]
    async fn list_puts_owner_first_with_statuses_and_roles() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.is_owner = true;
        ctx.employee.name = "Яна Владелец".into();
        db.insert_employee(&ctx).await.unwrap();
        let other = db.ctx().await.unwrap();
        insert_employee(&db, &other, "Чужой").await;
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        sqlx::query("UPDATE employees SET last_seen_at = $1 WHERE id = $2")
            .bind((now - SignedDuration::from_mins(1)).to_sqlx())
            .bind(ctx.employee.id)
            .execute(&db.pool)
            .await
            .unwrap();
        let blocked = insert_employee(&db, &ctx, "Борис").await;
        sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
            .bind(now.to_sqlx())
            .bind(blocked)
            .execute(&db.pool)
            .await
            .unwrap();
        let coach = insert_employee(&db, &ctx, "Анна").await;
        let role = uuid::Uuid::now_v7();
        sqlx::query("INSERT INTO roles (id, org_id, name) VALUES ($1, $2, 'Тренер')")
            .bind(role)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO employee_roles (employee_id, role_id) VALUES ($1, $2)")
            .bind(coach)
            .bind(role)
            .execute(&db.pool)
            .await
            .unwrap();

        let mut conn = db.pool.acquire().await.unwrap();
        let list = employee_list(&ctx, &mut conn, now).await.unwrap();
        let summary: Vec<_> = list
            .employees
            .iter()
            .map(|e| (e.name.as_str(), e.status, e.online, e.roles.len()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("Яна Владелец", EmployeeAccessStatus::Active, true, 0),
                ("Анна", EmployeeAccessStatus::NoAccess, false, 1),
                ("Борис", EmployeeAccessStatus::Blocked, false, 0),
            ]
        );
        assert_eq!(list.total, 3);
        let later = employee_list(&ctx, &mut conn, now + SignedDuration::from_mins(5))
            .await
            .unwrap();
        assert!(!later.employees[0].online);
    }

    #[tokio::test]
    async fn detail_has_overrides_and_selected_branches() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let id = insert_employee(&db, &ctx, "Анна").await;
        let branch = BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(branch)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE employees SET all_branches_access = false WHERE id = $1")
            .bind(id)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)")
            .bind(id)
            .bind(branch)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
             VALUES ($1, 'CAN_VIEW_FINANCE', true), ($1, 'CAN_USE_ASSISTANT', false)",
        )
        .bind(id)
        .execute(&db.pool)
        .await
        .unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let detail = employee_detail(&ctx, &mut conn, id, now).await.unwrap();
        assert_eq!(
            detail.granted_permissions,
            vec![UserPermission::CanViewFinance]
        );
        assert_eq!(
            detail.revoked_permissions,
            vec![UserPermission::CanUseAssistant]
        );
        assert!(!detail.all_branches_access);
        assert_eq!(detail.branch_ids, vec![branch]);
        let error = employee_detail(&other, &mut conn, id, now)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND");
    }

    #[tokio::test]
    async fn sessions_are_recent_first_and_foreign_need_owner() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let now = Timestamp::from_second(1_800_000_000).unwrap();
        let current = AuthSessionId::generate();
        let older = AuthSessionId::generate();
        let stale = AuthSessionId::generate();
        ctx.session_id = Some(current);
        for (id, seen_min_ago, ua) in [
            (older, 30, "curl/8"),
            (current, 1, "Mozilla/5.0 (Windows NT 10.0) Chrome/124.0"),
            (stale, 60 * 24 * 31, ""),
        ] {
            let seen = now - SignedDuration::from_mins(seen_min_ago);
            sqlx::query(
                "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, user_agent, ip, refresh_jti, rotated_at)
                 VALUES ($1, $2, $3, $4, $4, $5, '10.0.0.1', $1, $4)",
            )
            .bind(id)
            .bind(ctx.user_id)
            .bind(ctx.org_id)
            .bind(seen.to_sqlx())
            .bind(ua)
            .execute(&db.pool)
            .await
            .unwrap();
        }
        let mut conn = db.pool.acquire().await.unwrap();
        let since = now - SignedDuration::from_hours(30 * 24);
        let list = sessions(&ctx, &mut conn, ctx.employee.id, since)
            .await
            .unwrap();
        let ids: Vec<_> = list.items.iter().map(|s| (s.id, s.current)).collect();
        assert_eq!(ids, vec![(current, true), (older, false)]);
        assert_eq!(list.items[0].browser.as_deref(), Some("Chrome 124"));

        let other = insert_employee(&db, &ctx, "Без логина").await;
        let error = sessions(&ctx, &mut conn, other, since).await.unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        ctx.employee.is_owner = true;
        let empty = sessions(&ctx, &mut conn, other, since).await.unwrap();
        assert!(empty.items.is_empty());
        let error = sessions(&ctx, &mut conn, EmployeeId::generate(), since)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND");
    }
}
