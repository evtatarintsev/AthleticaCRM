//! Контексты запроса по схемам аутентификации спеки и трейт, которым роутеры `api` их получают
//! (design.md, D6, D10, D11).
//!
//! - [`EmployeeCtx`] — схема `EmployeeJwt`, аналог `EmployeeRequestContext`;
//! - [`ClientAccountCtx`] — схема `ClientJwt`, аналог `ClientAccountContext`;
//! - [`ClientProfileCtx`] — данные одного клиента для аккаунта кабинета, аналог `ClientProfileContext`;
//!   строится реализацией `XxxApi` после проверки подключённого доступа, а не роутером.
//!
//! Проверку токенов, сессий и загрузку сотрудника реализует `server` в [`AuthResolver`].

use std::collections::HashSet;
use std::future::Future;

use axum::http::request::Parts;
use uuid::Uuid;

use crate::errors::AppError;
use crate::ids::{
    AuthSessionId, BranchId, ClientAppAccountId, ClientAppSessionId, ClientId, EmployeeId, OrgId,
    UserId,
};
use crate::lang::Lang;
use crate::money::Currency;
use crate::permissions::UserPermission;

/// Контекст запроса сотрудника: claims токена, язык, адрес клиента и снимок сотрудника на начало запроса.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmployeeCtx {
    /// Язык запроса из `Accept-Language`.
    pub lang: Lang,
    /// Организация из токена.
    pub org_id: OrgId,
    /// Валюта организации.
    pub currency: Currency,
    /// Пользователь из токена.
    pub user_id: UserId,
    /// Текущий филиал из токена.
    pub branch_id: BranchId,
    /// Имя пользователя из токена.
    pub username: String,
    /// IP клиента (IPv4 или IPv6); `None`, если определить не удалось.
    pub client_ip: Option<String>,
    /// Сотрудник, выполняющий запрос.
    pub employee: EmployeeActor,
    /// Сессия входа токена; `None` только у служебного контекста проверки пароля.
    pub session_id: Option<AuthSessionId>,
}

impl EmployeeCtx {
    /// Есть ли у сотрудника запроса право [permission].
    pub fn has_permission(&self, permission: UserPermission) -> bool {
        self.employee.has_permission(permission)
    }
}

/// Сотрудник как актор запроса — то, что код Kotlin берёт у `ctx.employee`: идентификатор, имя, признаки
/// владельца и активности, права и доступные филиалы. Агрегат сотрудника для команд загружает `domain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmployeeActor {
    /// Идентификатор сотрудника.
    pub id: EmployeeId,
    /// Имя сотрудника.
    pub name: String,
    /// Владелец организации.
    pub is_owner: bool,
    /// Есть логин и нет блокировки — `Employee.isActive` (`EmployeeAccess.Active`).
    pub is_active: bool,
    /// Роли и персональные выдачи и отзывы прав.
    pub permissions: EmployeePermissions,
    /// Доступ к филиалам организации.
    pub available_branches: BranchAccess,
}

impl EmployeeActor {
    /// Есть ли у сотрудника право [permission]: у владельца организации есть все права независимо от ролей,
    /// выдач и отзывов (`DbEmployee.hasPermission`), остальным права даёт [`EmployeePermissions`].
    pub fn has_permission(&self, permission: UserPermission) -> bool {
        self.is_owner || self.permissions.has_permission(permission)
    }

    /// Есть ли у сотрудника доступ к филиалу [branch_id].
    pub fn has_access_to(&self, branch_id: BranchId) -> bool {
        self.available_branches.contains(branch_id)
    }
}

/// Права сотрудника — аналог `EmployeePermission`: отзыв сильнее выдачи, выдача сильнее ролей.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmployeePermissions {
    /// Роли сотрудника.
    pub roles: Vec<EmployeeRole>,
    /// Права, выданные персонально.
    pub granted: HashSet<UserPermission>,
    /// Права, отозванные персонально.
    pub revoked: HashSet<UserPermission>,
}

impl EmployeePermissions {
    /// Есть ли право [permission]: не отозвано и выдано персонально или есть в одной из ролей.
    pub fn has_permission(&self, permission: UserPermission) -> bool {
        if self.revoked.contains(&permission) {
            return false;
        }
        self.granted.contains(&permission)
            || self
                .roles
                .iter()
                .any(|role| role.permissions.contains(&permission))
    }
}

/// Роль сотрудника с её правами.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmployeeRole {
    /// Идентификатор роли.
    pub id: Uuid,
    /// Название роли.
    pub name: String,
    /// Права роли.
    pub permissions: Vec<UserPermission>,
}

/// Доступ сотрудника к филиалам — аналог `EmployeeBranchAccess`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchAccess {
    /// Все филиалы организации, включая будущие.
    All,
    /// Только перечисленные филиалы.
    Selected(Vec<BranchId>),
}

impl BranchAccess {
    /// Есть ли доступ к филиалу [branch_id].
    pub fn contains(&self, branch_id: BranchId) -> bool {
        match self {
            Self::All => true,
            Self::Selected(ids) => ids.contains(&branch_id),
        }
    }
}

/// Служебный контекст организации для фоновых операций (обработчики событий, планировщики) — аналог
/// `SystemRequestContext`: сотрудника нет, язык русский, валюта — организации (`SystemContexts.forOrg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemCtx {
    /// Организация операции.
    pub org_id: OrgId,
    /// Валюта организации.
    pub currency: Currency,
}

/// Кто выполняет операцию — сотрудник запроса или система; аналог `RequestContext` для агрегатов, которые
/// меняют и команды сотрудника, и фоновые операции (абонементы).
#[derive(Debug, Clone, Copy)]
pub enum Actor<'a> {
    /// Сотрудник запроса.
    Employee(&'a EmployeeCtx),
    /// Фоновая операция организации.
    System(&'a SystemCtx),
}

impl Actor<'_> {
    /// Организация операции.
    pub fn org_id(&self) -> OrgId {
        match self {
            Self::Employee(ctx) => ctx.org_id,
            Self::System(ctx) => ctx.org_id,
        }
    }

    /// Валюта организации.
    pub fn currency(&self) -> Currency {
        match self {
            Self::Employee(ctx) => ctx.currency,
            Self::System(ctx) => ctx.currency,
        }
    }

    /// Язык текстов ошибок: у системы — русский (`SystemContexts.forOrg`).
    pub fn lang(&self) -> Lang {
        match self {
            Self::Employee(ctx) => ctx.lang,
            Self::System(_) => Lang::Ru,
        }
    }

    /// Сотрудник-автор (`actingEmployeeId`); у системы — `None`.
    pub fn employee_id(&self) -> Option<EmployeeId> {
        match self {
            Self::Employee(ctx) => Some(ctx.employee.id),
            Self::System(_) => None,
        }
    }
}

impl<'a> From<&'a EmployeeCtx> for Actor<'a> {
    fn from(ctx: &'a EmployeeCtx) -> Self {
        Self::Employee(ctx)
    }
}

impl<'a> From<&'a SystemCtx> for Actor<'a> {
    fn from(ctx: &'a SystemCtx) -> Self {
        Self::System(ctx)
    }
}

/// Контекст запроса кабинета: аккаунт и сеанс из клиентского токена. У аккаунта нет организации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAccountCtx {
    /// Аккаунт кабинета из claim `accountId`.
    pub account_id: ClientAppAccountId,
    /// Сеанс из claim `sid`.
    pub session_id: ClientAppSessionId,
    /// Язык запроса.
    pub lang: Lang,
}

/// Контекст запроса кабинета по одному клиенту организации; строится только после проверки
/// подключённого доступа ([`CONNECTED_ACCESS_IDS`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientProfileCtx {
    /// Аккаунт кабинета.
    pub account_id: ClientAppAccountId,
    /// Сеанс аккаунта.
    pub session_id: ClientAppSessionId,
    /// Организация клиента.
    pub org_id: OrgId,
    /// Клиент, данные которого смотрит аккаунт.
    pub client_id: ClientId,
    /// Валюта организации.
    pub currency: Currency,
    /// Язык запроса.
    pub lang: Lang,
}

/// Подзапрос идентификаторов доступа, который сейчас даёт данные клиента `$3` организации `$2` аккаунту `$1`:
/// статус `CONNECTED`, номер аккаунта, кабинет организации включён, клиент не в архиве. Используют проекции
/// кабинета и команды от имени клиента: `EXISTS (…)` или `id IN (…)` — аналог
/// `ClientProfileContexts.CONNECTED_ACCESS_IDS`.
pub const CONNECTED_ACCESS_IDS: &str = "
    SELECT cpa.id FROM client_app_access cpa
    JOIN client_app_accounts cpacc ON cpacc.phone_digits = cpa.phone_digits AND cpacc.deleted_at IS NULL
    JOIN organizations cpo ON cpo.id = cpa.org_id AND cpo.client_app_enabled
    JOIN clients cpc ON cpc.id = cpa.client_id AND cpc.org_id = cpa.org_id AND cpc.state = 'ACTIVE'
    WHERE cpacc.id = $1 AND cpa.org_id = $2 AND cpa.client_id = $3 AND cpa.status = 'CONNECTED'
";

/// Клиент `$3` числится на занятии под псевдонимом `s`: есть строка журнала (в том числе разовое участие) или
/// запись в группу занятия активна на его дату. Общий для расписания кабинета и «Не придём» — аналог
/// `ClientProfileContexts.IN_SESSION`; номер параметра клиента тот же, что у [`CONNECTED_ACCESS_IDS`].
pub const IN_SESSION: &str = "
    (EXISTS (SELECT 1 FROM session_attendance isa WHERE isa.session_id = s.id AND isa.client_id = $3)
     OR EXISTS (SELECT 1 FROM enrollments ise
                WHERE ise.group_id = s.group_id AND ise.client_id = $3
                  AND ise.enrolled_at::date <= s.date AND (ise.left_at IS NULL OR ise.left_at::date >= s.date)))
";

/// Получение контекста запроса по схеме аутентификации операции — его вызывают сгенерированные роутеры
/// `api` до разбора тела, поэтому заблокированный или отозванный сеанс получает 401, а не 400.
///
/// Отказ — [`AppError`]: недействительный токен — [`AppError::Unauthorized`], блокировка и отзыв —
/// [`AppError::EmployeeBlocked`] и [`AppError::SessionRevoked`] (все — 401).
pub trait AuthResolver: Send + Sync + 'static {
    /// Контекст сотрудника по запросу [parts] (схема `EmployeeJwt`).
    fn employee(&self, parts: &Parts)
    -> impl Future<Output = Result<EmployeeCtx, AppError>> + Send;

    /// Контекст аккаунта кабинета по запросу [parts] (схема `ClientJwt`).
    fn client_account(
        &self,
        parts: &Parts,
    ) -> impl Future<Output = Result<ClientAccountCtx, AppError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(permissions: Vec<UserPermission>) -> EmployeeRole {
        EmployeeRole {
            id: Uuid::nil(),
            name: "Роль".into(),
            permissions,
        }
    }

    #[test]
    fn revoke_beats_grant_and_grant_beats_roles() {
        let permissions = EmployeePermissions {
            roles: vec![role(vec![
                UserPermission::CanViewFinance,
                UserPermission::CanManageTasks,
            ])],
            granted: HashSet::from([
                UserPermission::CanUseAssistant,
                UserPermission::CanViewReports,
            ]),
            revoked: HashSet::from([
                UserPermission::CanViewReports,
                UserPermission::CanManageTasks,
            ]),
        };
        assert!(permissions.has_permission(UserPermission::CanViewFinance));
        assert!(permissions.has_permission(UserPermission::CanUseAssistant));
        assert!(!permissions.has_permission(UserPermission::CanViewReports));
        assert!(!permissions.has_permission(UserPermission::CanManageTasks));
        assert!(!permissions.has_permission(UserPermission::CanManageWidgets));
    }

    #[test]
    fn owner_has_every_permission_despite_revokes() {
        let mut actor = EmployeeActor {
            id: EmployeeId::generate(),
            name: "Ада".into(),
            is_owner: true,
            is_active: true,
            permissions: EmployeePermissions {
                roles: Vec::new(),
                granted: HashSet::new(),
                revoked: HashSet::from(UserPermission::ALL),
            },
            available_branches: BranchAccess::All,
        };
        assert!(UserPermission::ALL.iter().all(|p| actor.has_permission(*p)));
        actor.is_owner = false;
        assert!(!UserPermission::ALL.iter().any(|p| actor.has_permission(*p)));
    }

    #[test]
    fn branch_access() {
        let branch = BranchId::generate();
        assert!(BranchAccess::All.contains(branch));
        assert!(BranchAccess::Selected(vec![branch]).contains(branch));
        assert!(!BranchAccess::Selected(vec![]).contains(branch));
    }
}
