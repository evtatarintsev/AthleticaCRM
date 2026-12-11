//! Сотрудники организации — аналог `domain/employees` (`Employees`/`DbEmployees`, `DbEmployee`, `EmployeeAccess`,
//! декораторы `AuditEmployee(s)` и `EmailEmployee(s)`). Команды над сотрудниками выполняет только владелец
//! организации (`PERMISSION_DENIED`); аудит и письмо с доступом пишет сам агрегат в той же транзакции.
//! Снимки аудита — как у Kotlin: создание — `NewEmployeeAuditRecord`, изменение и выдача доступа — `{}`
//! (`Json.encodeToString(Unit)`), блокировка, снятие блокировки и завершение сеанса — свои литералы.

use athletica_core::auth::{Actor, BranchAccess, EmployeeCtx};
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{AuthSessionId, BranchId, EmployeeId, UploadId, UserId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::NonBlankName;
use i18n::org::{
    AUTH_SESSION_NOT_FOUND, EMPLOYEE_ACCESS_ALREADY_SENT, EMPLOYEE_ALREADY_EXISTS,
    EMPLOYEE_CANNOT_BLOCK_SELF, EMPLOYEE_IS_BLOCKED, EMPLOYEE_NOT_FOUND,
    EMPLOYEE_OWNER_CANNOT_BE_BLOCKED, EMPLOYEES_MANAGE_DENIED,
};
use i18n::uploads::UPLOAD_NOT_FOUND;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Deserialize;
use serde_json::json;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

use crate::audit::{self, AuditAction};
use crate::mail::{employee_access_email, enqueue};
use crate::passwords::password_hash;
use crate::roles::{self, Role, distinct, permission_key};
use crate::uploads;

/// Проверяет, что сотрудник запроса [ctx] — владелец организации: только он управляет сотрудниками, их
/// ролями, доступом и сессиями (`requireManageEmployees`); иначе `PERMISSION_DENIED`.
pub fn require_manage_employees(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.employee.is_owner,
        "PERMISSION_DENIED",
        EMPLOYEES_MANAGE_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Доступ сотрудника к системе — `EmployeeAccess`: без логина, с логином или заблокирован (логин сохраняется).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmployeeAccess {
    /// Логин не выдан.
    NoLogin,
    /// Логин выдан, сотрудник работает в системе.
    Active(UserId),
    /// Заблокирован в момент `blocked_at`; логин, если был, сохраняется.
    Blocked {
        /// Логин, если был выдан.
        user_id: Option<UserId>,
        /// Момент блокировки.
        blocked_at: Timestamp,
    },
}

impl EmployeeAccess {
    /// Состояние по хранимым логину [user_id] и моменту блокировки [blocked_at].
    fn of(user_id: Option<UserId>, blocked_at: Option<Timestamp>) -> Self {
        match (blocked_at, user_id) {
            (Some(blocked_at), user_id) => Self::Blocked {
                user_id,
                blocked_at,
            },
            (None, Some(user_id)) => Self::Active(user_id),
            (None, None) => Self::NoLogin,
        }
    }

    /// Логин сотрудника; `None` — не выдан.
    pub fn user_id(self) -> Option<UserId> {
        match self {
            Self::NoLogin => None,
            Self::Active(user_id) => Some(user_id),
            Self::Blocked { user_id, .. } => user_id,
        }
    }
}

/// Выбор прав сотрудника из запроса: роли и персональные выдачи и отзывы — `EmployeePermissionSelection`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionSelection {
    /// Назначаемые роли.
    pub role_ids: Vec<Uuid>,
    /// Персонально выданные права.
    pub granted: Vec<UserPermission>,
    /// Персонально отозванные права.
    pub revoked: Vec<UserPermission>,
}

/// Права сотрудника с разрешёнными ролями — `EmployeePermission`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Permissions {
    /// Роли.
    roles: Vec<Role>,
    /// Выдачи без повторов.
    granted: Vec<UserPermission>,
    /// Отзывы без повторов.
    revoked: Vec<UserPermission>,
}

/// Роли выбора [selection] из каталога организации [ctx]; отсутствующая роль — `ROLE_NOT_FOUND`.
async fn resolve(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    selection: &PermissionSelection,
) -> Result<Permissions, AppError> {
    let ids = distinct(&selection.role_ids);
    let roles = roles::by_ids(ctx, tx, &ids).await?;
    athletica_core::ensure!(
        roles.len() == ids.len(),
        "ROLE_NOT_FOUND",
        "Роль не найдена"
    );
    Ok(Permissions {
        roles,
        granted: distinct(&selection.granted),
        revoked: distinct(&selection.revoked),
    })
}

/// Изменяемые поля сотрудника из запроса создания и правки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmployeeChanges {
    /// Имя.
    pub name: NonBlankName,
    /// Телефон.
    pub phone_no: Option<String>,
    /// Email для связи.
    pub email: Option<String>,
    /// Аватар.
    pub avatar_id: Option<UploadId>,
    /// Роли и права.
    pub permissions: PermissionSelection,
    /// Доступ к филиалам.
    pub branches: BranchAccess,
}

/// Сотрудник организации — агрегат.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Employee {
    /// Идентификатор.
    id: EmployeeId,
    /// Имя.
    name: String,
    /// Аватар.
    avatar_id: Option<UploadId>,
    /// Владелец организации.
    is_owner: bool,
    /// Доступ к системе.
    access: EmployeeAccess,
    /// Момент найма.
    joined_at: Timestamp,
    /// Телефон.
    phone_no: Option<String>,
    /// Email для связи.
    email: Option<String>,
    /// Роли и права.
    permissions: Permissions,
    /// Доступ к филиалам.
    branches: BranchAccess,
}

impl Employee {
    /// Идентификатор.
    pub fn id(&self) -> EmployeeId {
        self.id
    }

    /// Имя.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Аватар.
    pub fn avatar_id(&self) -> Option<UploadId> {
        self.avatar_id
    }

    /// Владелец организации.
    pub fn is_owner(&self) -> bool {
        self.is_owner
    }

    /// Доступ к системе.
    pub fn access(&self) -> EmployeeAccess {
        self.access
    }

    /// Момент найма.
    pub fn joined_at(&self) -> Timestamp {
        self.joined_at
    }

    /// Телефон.
    pub fn phone_no(&self) -> Option<&str> {
        self.phone_no.as_deref()
    }

    /// Email для связи.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// Роли `(идентификатор, название)`.
    pub fn roles(&self) -> impl Iterator<Item = (Uuid, &str)> {
        self.permissions
            .roles
            .iter()
            .map(|role| (role.id, role.name.as_str()))
    }

    /// Создаёт сотрудника [id] организации [ctx] с полями [changes], нанятого в момент [now], без логина;
    /// пишет создание в журнал аудита. Занятый идентификатор — `EMPLOYEE_ALREADY_EXISTS`, чужой аватар —
    /// `UPLOAD_NOT_FOUND`, отсутствующие роль и филиал — `ROLE_NOT_FOUND` и `BRANCH_NOT_FOUND`.
    pub async fn create(
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: EmployeeId,
        changes: EmployeeChanges,
        now: Timestamp,
    ) -> Result<Self, AppError> {
        require_manage_employees(ctx)?;
        let permissions = resolve(ctx, tx, &changes.permissions).await?;
        let branch_ids = resolve_branches(ctx, tx, &changes.branches).await?;
        if let Some(avatar_id) = changes.avatar_id {
            athletica_core::ensure!(
                uploads::in_org(tx, ctx.org_id, avatar_id).await?,
                "UPLOAD_NOT_FOUND",
                UPLOAD_NOT_FOUND.get(ctx.lang)
            );
        }
        sqlx::query(
            "INSERT INTO employees (id, org_id, name, avatar_id, phone_no, email, all_branches_access, joined_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(changes.name.as_str())
        .bind(changes.avatar_id)
        .bind(&changes.phone_no)
        .bind(&changes.email)
        .bind(branch_ids.is_none())
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await
        .on_violation("employees_avatar_id_fkey", || {
            AppError::domain("UPLOAD_NOT_FOUND", UPLOAD_NOT_FOUND.get(ctx.lang))
        })
        .on_violation("employees_pkey", || {
            AppError::domain("EMPLOYEE_ALREADY_EXISTS", EMPLOYEE_ALREADY_EXISTS.get(ctx.lang))
        })?;
        let employee = Self {
            id,
            name: changes.name.into(),
            avatar_id: changes.avatar_id,
            is_owner: false,
            access: EmployeeAccess::NoLogin,
            joined_at: now,
            phone_no: changes.phone_no,
            email: changes.email,
            permissions,
            branches: changes.branches,
        };
        employee.write_links(tx, branch_ids.as_deref()).await?;
        let data = json!({
            "id": employee.id,
            "name": employee.name,
            "phoneNo": employee.phone_no,
            "email": employee.email,
        });
        audit::log(ctx, tx, AuditAction::Create, "employee", id, Some(data)).await?;
        Ok(employee)
    }

    /// Копия с полями [changes], без записи; права разрешаются по каталогу ролей (`ROLE_NOT_FOUND`).
    pub async fn with_new(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        changes: EmployeeChanges,
    ) -> Result<Self, AppError> {
        require_manage_employees(ctx)?;
        let permissions = resolve(ctx, tx, &changes.permissions).await?;
        Ok(Self {
            name: changes.name.into(),
            permissions,
            email: changes.email,
            avatar_id: changes.avatar_id,
            phone_no: changes.phone_no,
            branches: changes.branches,
            ..self
        })
    }

    /// Сохраняет сотрудника и пишет изменение в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        self.write(ctx, tx).await?;
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "employee",
            self.id,
            Some(json!({})),
        )
        .await
    }

    /// Выдаёт сотруднику логин [email] с паролем [password] (только без логина) и ставит в очередь письмо
    /// с доступом. Заблокированному — `EMPLOYEE_BLOCKED`, с логином — `EMPLOYEE_ACCESS_ALREADY_SENT`, занятый
    /// логин — `LOGIN_TAKEN`.
    pub async fn invite(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        email: String,
        password: &str,
    ) -> Result<(), AppError> {
        require_manage_employees(ctx)?;
        match self.access {
            EmployeeAccess::NoLogin => {}
            EmployeeAccess::Active(_) => {
                return Err(AppError::domain(
                    "EMPLOYEE_ACCESS_ALREADY_SENT",
                    EMPLOYEE_ACCESS_ALREADY_SENT.get(ctx.lang),
                ));
            }
            EmployeeAccess::Blocked { .. } => {
                return Err(AppError::domain(
                    "EMPLOYEE_BLOCKED",
                    EMPLOYEE_IS_BLOCKED.get(ctx.lang),
                ));
            }
        }
        let user_id = UserId::generate();
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, $3)")
            .bind(user_id)
            .bind(&email)
            .bind(password_hash(password)?)
            .execute(&mut *tx)
            .await
            .on_violation("users_login_key", || {
                AppError::domain(
                    "LOGIN_TAKEN",
                    "Пользователь с таким email уже зарегистрирован",
                )
            })?;
        let name = self.name.clone();
        let invited = Self {
            access: EmployeeAccess::Active(user_id),
            email: Some(email.clone()),
            ..self
        };
        invited.write(ctx, tx).await?;
        enqueue(
            tx,
            ctx.org_id,
            &employee_access_email(&name, &email, password),
        )
        .await?;
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "employee",
            invited.id,
            Some(json!({})),
        )
        .await
    }

    /// Блокирует сотрудника в момент [now] и завершает все его сессии; повторная блокировка ничего не меняет.
    /// Владельца и самого себя — нельзя.
    pub async fn block(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<(), AppError> {
        self.ensure_blockable(ctx)?;
        if !matches!(self.access, EmployeeAccess::Blocked { .. }) {
            self.update_blocked_at(ctx, tx, Some(now)).await?;
            if let Some(user_id) = self.access.user_id() {
                sqlx::query("DELETE FROM auth_sessions WHERE user_id = $1")
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        let data = json!({ "blocked": true });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "employee",
            self.id,
            Some(data),
        )
        .await
    }

    /// Снимает блокировку, логин сохраняется; снятие с незаблокированного ничего не меняет.
    pub async fn unblock(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        require_manage_employees(ctx)?;
        if matches!(self.access, EmployeeAccess::Blocked { .. }) {
            self.update_blocked_at(ctx, tx, None).await?;
        }
        let data = json!({ "blocked": false });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "employee",
            self.id,
            Some(data),
        )
        .await
    }

    /// Завершает сеанс входа [session_id] сотрудника; правила — как у [`Employee::block`], чужой или
    /// несуществующий сеанс — `AUTH_SESSION_NOT_FOUND`.
    pub async fn terminate_session(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        session_id: AuthSessionId,
    ) -> Result<(), AppError> {
        self.ensure_blockable(ctx)?;
        let user_id = athletica_core::ensure_some!(
            self.access.user_id(),
            "AUTH_SESSION_NOT_FOUND",
            AUTH_SESSION_NOT_FOUND.get(ctx.lang)
        );
        let deleted = sqlx::query("DELETE FROM auth_sessions WHERE id = $1 AND user_id = $2")
            .bind(session_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        athletica_core::ensure!(
            deleted == 1,
            "AUTH_SESSION_NOT_FOUND",
            AUTH_SESSION_NOT_FOUND.get(ctx.lang)
        );
        let data = json!({ "terminatedSession": session_id });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "employee",
            self.id,
            Some(data),
        )
        .await
    }

    /// Запрос делает владелец, а сотрудник не владелец и не автор запроса — только такого можно блокировать
    /// и лишать сессий.
    fn ensure_blockable(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        require_manage_employees(ctx)?;
        athletica_core::ensure!(
            !self.is_owner,
            "EMPLOYEE_OWNER_CANNOT_BE_BLOCKED",
            EMPLOYEE_OWNER_CANNOT_BE_BLOCKED.get(ctx.lang)
        );
        athletica_core::ensure!(
            self.id != ctx.employee.id,
            "EMPLOYEE_CANNOT_BLOCK_SELF",
            EMPLOYEE_CANNOT_BLOCK_SELF.get(ctx.lang)
        );
        Ok(())
    }

    /// Записывает момент блокировки [blocked_at]; `None` снимает блокировку.
    async fn update_blocked_at(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        blocked_at: Option<Timestamp>,
    ) -> Result<(), AppError> {
        let updated =
            sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2 AND org_id = $3")
                .bind(blocked_at.map(|at| at.to_sqlx()))
                .bind(self.id)
                .bind(ctx.org_id)
                .execute(tx)
                .await?
                .rows_affected();
        athletica_core::ensure!(
            updated == 1,
            "EMPLOYEE_NOT_FOUND",
            EMPLOYEE_NOT_FOUND.get(ctx.lang)
        );
        Ok(())
    }

    /// Записывает поля, роли, выдачи, отзывы и филиалы сотрудника — `DbEmployee.save` без аудита.
    async fn write(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        let branch_ids = resolve_branches(ctx, tx, &self.branches).await?;
        if let Some(avatar_id) = self.avatar_id {
            athletica_core::ensure!(
                uploads::in_org(tx, ctx.org_id, avatar_id).await?,
                "UPLOAD_NOT_FOUND",
                UPLOAD_NOT_FOUND.get(ctx.lang)
            );
        }
        let updated = sqlx::query(
            "UPDATE employees
             SET user_id = $1, name = $2, avatar_id = $3, phone_no = $4, email = $5, all_branches_access = $6
             WHERE id = $7 AND org_id = $8",
        )
        .bind(self.access.user_id())
        .bind(&self.name)
        .bind(self.avatar_id)
        .bind(&self.phone_no)
        .bind(&self.email)
        .bind(branch_ids.is_none())
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .on_violation("employees_avatar_id_fkey", || {
            AppError::domain("UPLOAD_NOT_FOUND", UPLOAD_NOT_FOUND.get(ctx.lang))
        })?
        .rows_affected();
        athletica_core::ensure!(
            updated == 1,
            "EMPLOYEE_NOT_FOUND",
            EMPLOYEE_NOT_FOUND.get(ctx.lang)
        );
        for table in [
            "employee_roles",
            "employee_permission_overrides",
            "employee_branches",
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE employee_id = $1"))
                .bind(self.id)
                .execute(&mut *tx)
                .await?;
        }
        self.write_links(tx, branch_ids.as_deref()).await
    }

    /// Записывает роли, выдачи и отзывы прав и выбранные филиалы [branch_ids] сотрудника.
    async fn write_links(
        &self,
        tx: &mut PgConnection,
        branch_ids: Option<&[BranchId]>,
    ) -> Result<(), AppError> {
        for role in &self.permissions.roles {
            sqlx::query("INSERT INTO employee_roles (employee_id, role_id) VALUES ($1, $2)")
                .bind(self.id)
                .bind(role.id)
                .execute(&mut *tx)
                .await?;
        }
        let overrides = self
            .permissions
            .granted
            .iter()
            .map(|p| (p, true))
            .chain(self.permissions.revoked.iter().map(|p| (p, false)));
        for (permission, granted) in overrides {
            sqlx::query(
                "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
                 VALUES ($1, $2, $3)",
            )
            .bind(self.id)
            .bind(permission_key(*permission))
            .bind(granted)
            .execute(&mut *tx)
            .await?;
        }
        for branch_id in branch_ids.unwrap_or_default() {
            sqlx::query("INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)")
                .bind(self.id)
                .bind(branch_id)
                .execute(&mut *tx)
                .await?;
        }
        Ok(())
    }
}

/// Активные сотрудники организации [ctx] с доступом к филиалу [branch_id] — `Employees.activeIdsWithAccessTo`.
pub async fn active_ids_with_access_to(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    branch_id: BranchId,
) -> Result<Vec<EmployeeId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT e.id
           FROM employees e
          WHERE e.org_id = $1
            AND e.user_id IS NOT NULL AND e.blocked_at IS NULL
            AND (e.all_branches_access
                 OR EXISTS (SELECT 1 FROM employee_branches eb
                             WHERE eb.employee_id = e.id AND eb.branch_id = $2))",
    )
    .bind(ctx.org_id)
    .bind(branch_id)
    .fetch_all(tx)
    .await?)
}

/// Может ли сотрудник [id] организации [actor] работать в системе — логин выдан и не заблокирован
/// (`employees.byIds(listOf(id)).any { it.isActive }`); сотрудника нет — `false`.
pub async fn is_active(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: EmployeeId,
) -> Result<bool, AppError> {
    let found: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM employees e
          WHERE e.id = $1 AND e.org_id = $2 AND e.user_id IS NOT NULL AND e.blocked_at IS NULL",
    )
    .bind(id)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?;
    Ok(found.is_some())
}

/// Проверяет действующий доступ сотрудника [id] в организации [actor] и удерживает
/// строку активного сотрудника от изменения до конца транзакции [tx].
pub(crate) async fn lock_active(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: EmployeeId,
) -> Result<bool, AppError> {
    let active = sqlx::query_scalar(&format!(
        "SELECT TRUE FROM employees e
          WHERE e.id = $1 AND e.org_id = $2 AND {}
          FOR SHARE",
        crate::auth::EMPLOYEE_ACTIVE_SQL
    ))
    .bind(id)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?;
    Ok(active.unwrap_or(false))
}

/// Филиалы выборочного доступа [access] из организации [ctx] (`BRANCH_NOT_FOUND`, если какого-то нет);
/// `None` — доступ ко всем филиалам.
async fn resolve_branches(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    access: &BranchAccess,
) -> Result<Option<Vec<BranchId>>, AppError> {
    match access {
        BranchAccess::All => Ok(None),
        BranchAccess::Selected(ids) => Ok(Some(
            crate::branches::by_ids(ctx, tx, ids)
                .await?
                .iter()
                .map(|branch| branch.id())
                .collect(),
        )),
    }
}

/// Сотрудник [id] организации [ctx]; `EMPLOYEE_NOT_FOUND`, если его нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: EmployeeId,
) -> Result<Employee, AppError> {
    let row: Option<EmployeeRow> = sqlx::query_as(BY_ID_SQL)
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(tx)
        .await?;
    let row =
        athletica_core::ensure_some!(row, "EMPLOYEE_NOT_FOUND", EMPLOYEE_NOT_FOUND.get(ctx.lang));
    Ok(row.into_employee())
}

/// Сотрудник с ролями, правами, выдачами, отзывами и филиалами одним запросом — `DbEmployees.BY_IDS_SQL`.
const BY_ID_SQL: &str = "
    SELECT
        e.id, e.user_id, e.name, e.avatar_id, e.is_owner, e.blocked_at, e.joined_at,
        e.phone_no, e.email, e.all_branches_access,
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

/// Строка [`BY_ID_SQL`].
#[derive(sqlx::FromRow)]
struct EmployeeRow {
    /// Идентификатор.
    id: EmployeeId,
    /// Логин.
    user_id: Option<UserId>,
    /// Имя.
    name: String,
    /// Аватар.
    avatar_id: Option<UploadId>,
    /// Владелец.
    is_owner: bool,
    /// Момент блокировки.
    blocked_at: Option<jiff_sqlx::Timestamp>,
    /// Момент найма.
    joined_at: jiff_sqlx::Timestamp,
    /// Телефон.
    phone_no: Option<String>,
    /// Email.
    email: Option<String>,
    /// Доступ ко всем филиалам.
    all_branches_access: bool,
    /// Роли с правами.
    roles: Json<Vec<RoleRow>>,
    /// Выдачи.
    granted: Json<Vec<UserPermission>>,
    /// Отзывы.
    revoked: Json<Vec<UserPermission>>,
    /// Выбранные филиалы.
    branch_ids: Json<Vec<BranchId>>,
}

/// Роль в JSON-агрегате [`BY_ID_SQL`].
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
    /// Агрегат из строки.
    fn into_employee(self) -> Employee {
        Employee {
            id: self.id,
            name: self.name,
            avatar_id: self.avatar_id,
            is_owner: self.is_owner,
            access: EmployeeAccess::of(self.user_id, self.blocked_at.map(|at| at.to_jiff())),
            joined_at: self.joined_at.to_jiff(),
            phone_no: self.phone_no,
            email: self.email,
            permissions: Permissions {
                roles: self
                    .roles
                    .0
                    .into_iter()
                    .map(|role| Role {
                        id: role.id,
                        name: role.name,
                        permissions: distinct(&role.permissions),
                    })
                    .collect(),
                granted: self.granted.0,
                revoked: self.revoked.0,
            },
            branches: if self.all_branches_access {
                BranchAccess::All
            } else {
                BranchAccess::Selected(self.branch_ids.0)
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passwords::password_matches;
    use athletica_core::testing::TestDb;

    fn changes(name: &str) -> EmployeeChanges {
        EmployeeChanges {
            name: NonBlankName::try_from(name.to_owned()).unwrap(),
            phone_no: Some("+79990000000".into()),
            email: None,
            avatar_id: None,
            permissions: PermissionSelection::default(),
            branches: BranchAccess::All,
        }
    }

    fn at(value: &str) -> Timestamp {
        value.parse().unwrap()
    }

    async fn audit_data(tx: &mut PgConnection, id: EmployeeId) -> Vec<(String, serde_json::Value)> {
        sqlx::query_as::<_, (String, Json<serde_json::Value>)>(
            "SELECT action_type, data FROM audit_logs WHERE entity_id = $1 ORDER BY id",
        )
        .bind(id)
        .fetch_all(tx)
        .await
        .unwrap()
        .into_iter()
        .map(|(action, data)| (action, data.0))
        .collect()
    }

    async fn owner(db: &TestDb) -> EmployeeCtx {
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.is_owner = true;
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    #[tokio::test]
    async fn owner_creates_and_updates_employee_with_audit() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let role = Uuid::now_v7();
        Role::new(
            role,
            NonBlankName::try_from("Тренер".to_owned()).unwrap(),
            &[],
        )
        .create(&ctx, &mut tx)
        .await
        .unwrap();
        let id = EmployeeId::generate();
        Employee::create(
            &ctx,
            &mut tx,
            id,
            changes("Иван"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap();
        let employee = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(employee.access(), EmployeeAccess::NoLogin);
        assert_eq!(employee.joined_at(), at("2026-03-01T09:00:00Z"));

        let mut update = changes("Пётр");
        update.permissions = PermissionSelection {
            role_ids: vec![role, role],
            granted: vec![UserPermission::CanViewReports],
            revoked: vec![UserPermission::CanUseAssistant],
        };
        employee
            .with_new(&ctx, &mut tx, update)
            .await
            .unwrap()
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let saved = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(saved.name(), "Пётр");
        assert_eq!(saved.roles().collect::<Vec<_>>(), vec![(role, "Тренер")]);
        assert_eq!(
            saved.permissions.granted,
            vec![UserPermission::CanViewReports]
        );
        assert_eq!(
            saved.permissions.revoked,
            vec![UserPermission::CanUseAssistant]
        );
        assert_eq!(
            audit_data(&mut tx, id).await,
            vec![
                (
                    "create".into(),
                    json!({"id": id, "name": "Иван", "phoneNo": "+79990000000", "email": null})
                ),
                ("update".into(), json!({})),
            ]
        );

        let mut missing = changes("Пётр");
        missing.permissions.role_ids = vec![Uuid::now_v7()];
        let error = saved.with_new(&ctx, &mut tx, missing).await.unwrap_err();
        assert_eq!(error.code(), "ROLE_NOT_FOUND");
        let error = Employee::create(
            &ctx,
            &mut tx,
            id,
            changes("Дубль"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn foreign_org_avatar_is_not_found() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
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
        let with_avatar = || EmployeeChanges {
            avatar_id: Some(foreign_file),
            ..changes("Иван")
        };
        let mut tx = db.pool.begin().await.unwrap();
        let id = EmployeeId::generate();
        let moment = at("2026-03-01T09:00:00Z");
        let error = Employee::create(&ctx, &mut tx, id, with_avatar(), moment)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "UPLOAD_NOT_FOUND");
        Employee::create(&ctx, &mut tx, id, changes("Иван"), moment)
            .await
            .unwrap();
        let error = by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new(&ctx, &mut tx, with_avatar())
            .await
            .unwrap()
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "UPLOAD_NOT_FOUND");
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap().avatar_id(), None);
    }

    #[tokio::test]
    async fn only_owner_manages_employees() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let error = Employee::create(
            &ctx,
            &mut tx,
            EmployeeId::generate(),
            changes("Иван"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        let error = by_id(&ctx, &mut tx, EmployeeId::generate())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_NOT_FOUND");
    }

    fn denied<T>(result: Result<T, AppError>) {
        assert_eq!(result.err().unwrap().code(), "PERMISSION_DENIED");
    }

    #[tokio::test]
    async fn employee_commands_need_owner() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let id = EmployeeId::generate();
        let employee = Employee::create(
            &owner,
            &mut tx,
            id,
            changes("Иван"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap();
        let mut ctx = owner.clone();
        ctx.employee.is_owner = false;
        denied(
            employee
                .clone()
                .with_new(&ctx, &mut tx, changes("Пётр"))
                .await,
        );
        denied(
            employee
                .clone()
                .invite(&ctx, &mut tx, "ivan@example.com".into(), "p")
                .await,
        );
        denied(
            employee
                .block(&ctx, &mut tx, at("2026-03-02T09:00:00Z"))
                .await,
        );
        denied(employee.unblock(&ctx, &mut tx).await);
        denied(
            employee
                .terminate_session(&ctx, &mut tx, AuthSessionId::generate())
                .await,
        );
        assert_eq!(by_id(&ctx, &mut tx, id).await.unwrap(), employee);
        assert_eq!(audit_data(&mut tx, id).await.len(), 1);

        employee
            .block(&owner, &mut tx, at("2026-03-02T09:00:00Z"))
            .await
            .unwrap();
        let error = by_id(&owner, &mut tx, id)
            .await
            .unwrap()
            .invite(&owner, &mut tx, "ivan@example.com".into(), "p")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_BLOCKED");
    }

    #[tokio::test]
    async fn invite_creates_login_and_queues_email() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let id = EmployeeId::generate();
        let employee = Employee::create(
            &ctx,
            &mut tx,
            id,
            changes("Иван"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap();
        let login = format!("{}@example.com", Uuid::now_v7());
        employee
            .invite(&ctx, &mut tx, login.clone(), "s3cret-pass")
            .await
            .unwrap();
        let invited = by_id(&ctx, &mut tx, id).await.unwrap();
        let user_id = invited.access().user_id().unwrap();
        assert_eq!(invited.email(), Some(login.as_str()));
        let (stored_login, hash): (String, String) =
            sqlx::query_as("SELECT login, password_hash FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(stored_login, login);
        assert!(password_matches("s3cret-pass", &hash));
        let (to, subject): (Vec<String>, String) =
            sqlx::query_as("SELECT to_addresses, subject FROM org_emails WHERE org_id = $1")
                .bind(ctx.org_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(to, vec![login.clone()]);
        assert_eq!(subject, employee_access_email("Иван", &login, "x").subject);
        assert_eq!(audit_data(&mut tx, id).await.last().unwrap().1, json!({}));

        let error = invited
            .invite(&ctx, &mut tx, "other@example.com".into(), "p")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_ACCESS_ALREADY_SENT");
        let second = Employee::create(
            &ctx,
            &mut tx,
            EmployeeId::generate(),
            changes("Пётр"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap();
        let error = second.invite(&ctx, &mut tx, login, "p").await.unwrap_err();
        assert_eq!(error.code(), "LOGIN_TAKEN");
    }

    #[tokio::test]
    async fn block_ends_sessions_and_unblock_keeps_login() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let id = EmployeeId::generate();
        Employee::create(
            &ctx,
            &mut tx,
            id,
            changes("Иван"),
            at("2026-03-01T09:00:00Z"),
        )
        .await
        .unwrap()
        .invite(
            &ctx,
            &mut tx,
            format!("{}@example.com", Uuid::now_v7()),
            "p",
        )
        .await
        .unwrap();
        let employee = by_id(&ctx, &mut tx, id).await.unwrap();
        let user_id = employee.access().user_id().unwrap();
        let sessions = [AuthSessionId::generate(), AuthSessionId::generate()];
        for session in sessions {
            sqlx::query(
                "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, refresh_jti, rotated_at)
                 VALUES ($1, $2, $3, '2026-03-01T09:00:00Z', '2026-03-01T09:00:00Z', $1, '2026-03-01T09:00:00Z')",
            )
            .bind(session)
            .bind(user_id)
            .bind(ctx.org_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        employee
            .terminate_session(&ctx, &mut tx, sessions[0])
            .await
            .unwrap();
        let error = employee
            .terminate_session(&ctx, &mut tx, sessions[0])
            .await
            .unwrap_err();
        assert_eq!(error.code(), "AUTH_SESSION_NOT_FOUND");

        employee
            .block(&ctx, &mut tx, at("2026-03-02T09:00:00Z"))
            .await
            .unwrap();
        let blocked = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            blocked.access(),
            EmployeeAccess::Blocked {
                user_id: Some(user_id),
                blocked_at: at("2026-03-02T09:00:00Z")
            }
        );
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(left, 0);
        blocked.unblock(&ctx, &mut tx).await.unwrap();
        assert_eq!(
            by_id(&ctx, &mut tx, id).await.unwrap().access(),
            EmployeeAccess::Active(user_id)
        );
        let actions: Vec<_> = audit_data(&mut tx, id)
            .await
            .into_iter()
            .map(|(_, data)| data)
            .collect();
        assert_eq!(
            actions[2..],
            [
                json!({"terminatedSession": sessions[0]}),
                json!({"blocked": true}),
                json!({"blocked": false}),
            ]
        );

        let me = by_id(&ctx, &mut tx, ctx.employee.id).await.unwrap();
        let error = me
            .block(&ctx, &mut tx, at("2026-03-02T09:00:00Z"))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "EMPLOYEE_OWNER_CANNOT_BE_BLOCKED");
    }
}
