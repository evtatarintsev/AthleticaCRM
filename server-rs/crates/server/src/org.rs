//! Раздел 2 «Организация и сотрудники» — реализации `OrgApi`, `EmployeesApi`, `RolesApi`, `ProfileApi`,
//! `UserDisplaySettingsApi` и `AuditApi` (аналоги `routes/OrgRoutes.kt`, `EmployeesRoutes.kt`,
//! `ProfileRoutes.kt`, `DisplaySettingsRoutes.kt`, `AuditRoutes.kt`).
//!
//! Шаблон — раздел 1 (`refdata.rs`): команда открывает транзакцию и вызывает `domain`, чтение — проекцию `read`.
//! Время найма, блокировки и присутствия — бизнес-часы; сроки сессий и писем подтверждения — системное время
//! ([`system_now`]), как у Kotlin.

use std::sync::Arc;

use api::generated::audit::{AuditApi, audit_routes};
use api::generated::employees::{EmployeesApi, employees_routes};
use api::generated::models::{
    AttendanceControlSettingsResponse, AuditLogListResponse, AuditLogUsersResponse, AuthMeResponse,
    BlockEmployeeRequest, ChangePasswordRequest, ClientCardSectionsResponse, CreateEmployeeRequest,
    CreateRoleRequest, DashboardWidget, DisplaySettings, EmployeeAccessStatus,
    EmployeeDetailResponse, EmployeeListItem, EmployeeListResponse, EmployeeRole,
    MedicalCertificateSettingsResponse, OrgSettingsResponse, ResendEmailConfirmationResponse,
    ResendEmailStatus, RoleItem, RoleListResponse, SavedViewSchema, SendEmployeeAccessRequest,
    SessionListResponse, TerminateEmployeeSessionRequest, UnblockEmployeeRequest,
    UpdateAttendanceControlSettingsRequest, UpdateClientCardSectionsRequest, UpdateEmployeeRequest,
    UpdateMeRequest, UpdateMedicalCertificateSettingsRequest, UpdateOrgSettingsRequest,
    UpdateRoleRequest,
};
use api::generated::org::{OrgApi, org_routes};
use api::generated::profile::{ProfileApi, profile_routes};
use api::generated::roles::{RolesApi, roles_routes};
use api::generated::user_display_settings::{UserDisplaySettingsApi, user_display_settings_routes};
use api::support::Call;
use athletica_core::auth::{BranchAccess, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, RawUuid, UserId};
use athletica_core::permissions::UserPermission;
use athletica_core::time::Instant;
use athletica_core::values::NonBlankName;
use axum::Router;
use domain::employees::{self, Employee, EmployeeChanges, PermissionSelection};
use domain::org::{self, AttendanceControl, ClientCardSections, JournalCloseDelay};
use domain::profile::{self, ResendResult};
use domain::roles::{self, Role};
use read::audit::AuditLogQuery;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::auth::{REFRESH_TOKEN_TTL, system_now};
use crate::state::AppState;

/// Маршруты раздела над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    Router::new()
        .merge(org_routes(state.clone(), state.clone()))
        .merge(employees_routes(state.clone(), state.clone()))
        .merge(roles_routes(state.clone(), state.clone()))
        .merge(profile_routes(state.clone(), state.clone()))
        .merge(user_display_settings_routes(state.clone(), state.clone()))
        .merge(audit_routes(state.clone(), state.clone()))
}

impl OrgApi for AppState {
    async fn attendance_control(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AttendanceControlSettingsResponse, AppError> {
        let control = AttendanceControl::current(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(attendance_control_response(control))
    }

    async fn attendance_control_update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateAttendanceControlSettingsRequest,
    ) -> Result<AttendanceControlSettingsResponse, AppError> {
        let delay = JournalCloseDelay::parse(body.overdue_task_delay_minutes)?;
        let mut tx = self.db.begin().await?;
        let control = AttendanceControl {
            overdue_task_enabled: body.overdue_task_enabled,
            overdue_task_delay: delay,
        };
        control.save(&ctx, &mut tx).await?;
        tx.commit().await?;
        Ok(attendance_control_response(control))
    }

    async fn client_card(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<ClientCardSectionsResponse, AppError> {
        let sections = ClientCardSections::current(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(client_card_response(sections))
    }

    async fn client_card_update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateClientCardSectionsRequest,
    ) -> Result<ClientCardSectionsResponse, AppError> {
        let sections = ClientCardSections {
            tasks: body.tasks,
            notes: body.notes,
            chat: body.chat,
            documents: body.documents,
        };
        let mut tx = self.db.begin().await?;
        sections.save(&ctx, &mut tx).await?;
        tx.commit().await?;
        Ok(client_card_response(sections))
    }

    async fn medical_certificates(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<MedicalCertificateSettingsResponse, AppError> {
        let enabled =
            org::medical_certificates_enabled(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(MedicalCertificateSettingsResponse { enabled })
    }

    async fn medical_certificates_update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateMedicalCertificateSettingsRequest,
    ) -> Result<MedicalCertificateSettingsResponse, AppError> {
        let mut tx = self.db.begin().await?;
        org::update_medical_certificates(&ctx, &mut tx, body.enabled).await?;
        tx.commit().await?;
        Ok(MedicalCertificateSettingsResponse {
            enabled: body.enabled,
        })
    }

    async fn settings(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<OrgSettingsResponse, AppError> {
        let organization = org::current(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(org_settings_response(&organization))
    }

    async fn settings_update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateOrgSettingsRequest,
    ) -> Result<OrgSettingsResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let organization = org::current(&ctx, &mut tx)
            .await?
            .with_new(body.name, body.timezone);
        organization.save(&ctx, &mut tx).await?;
        tx.commit().await?;
        Ok(org_settings_response(&organization))
    }
}

/// Ответ с настройками контроля посещаемости.
fn attendance_control_response(control: AttendanceControl) -> AttendanceControlSettingsResponse {
    AttendanceControlSettingsResponse {
        overdue_task_enabled: control.overdue_task_enabled,
        overdue_task_delay_minutes: control.overdue_task_delay.minutes(),
    }
}

/// Ответ с включаемыми разделами карточки клиента.
fn client_card_response(sections: ClientCardSections) -> ClientCardSectionsResponse {
    ClientCardSectionsResponse {
        tasks: sections.tasks,
        notes: sections.notes,
        chat: sections.chat,
        documents: sections.documents,
    }
}

/// Ответ с настройками организации.
fn org_settings_response(organization: &org::Organization) -> OrgSettingsResponse {
    OrgSettingsResponse {
        name: organization.name().to_owned(),
        timezone: organization.timezone().to_owned(),
        currency: organization.currency(),
    }
}

impl EmployeesApi for AppState {
    async fn block(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: BlockEmployeeRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.employee_id).await?;
        employee.block(&ctx, &mut tx, self.clock.now()).await?;
        Ok(tx.commit().await?)
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateEmployeeRequest,
    ) -> Result<EmployeeListItem, AppError> {
        let changes = employee_changes(
            body.name,
            body.phone_no,
            body.email,
            body.avatar_id,
            PermissionSelection {
                role_ids: body.role_ids.into_iter().map(|id| id.0).collect(),
                granted: body.granted_permissions,
                revoked: body.revoked_permissions,
            },
            body.all_branches_access,
            body.branch_ids,
        );
        let mut tx = self.db.begin().await?;
        let employee = Employee::create(&ctx, &mut tx, body.id, changes, self.clock.now()).await?;
        tx.commit().await?;
        Ok(EmployeeListItem {
            id: employee.id(),
            name: employee.name().to_owned(),
            avatar_id: employee.avatar_id(),
            is_owner: employee.is_owner(),
            status: EmployeeAccessStatus::NoAccess,
            last_seen_at: None,
            online: false,
            joined_at: Instant(employee.joined_at()),
            roles: employee
                .roles()
                .map(|(id, name)| EmployeeRole {
                    id: RawUuid(id),
                    name: name.to_owned(),
                })
                .collect(),
            phone_no: employee.phone_no().map(str::to_owned),
            email: employee.email().map(str::to_owned),
        })
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: EmployeeId,
    ) -> Result<EmployeeDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::employees::employee_detail(&ctx, &mut conn, id, self.clock.now()).await
    }

    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<EmployeeListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::employees::employee_list(&ctx, &mut conn, self.clock.now()).await
    }

    async fn send_access(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SendEmployeeAccessRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.employee_id).await?;
        employee
            .invite(&ctx, &mut tx, body.email, &body.password)
            .await?;
        Ok(tx.commit().await?)
    }

    async fn sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        employee_id: EmployeeId,
    ) -> Result<SessionListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let since = system_now() - REFRESH_TOKEN_TTL;
        read::employees::sessions(&ctx, &mut conn, employee_id, since).await
    }

    async fn sessions_terminate(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TerminateEmployeeSessionRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.employee_id).await?;
        employee
            .terminate_session(&ctx, &mut tx, body.session_id)
            .await?;
        Ok(tx.commit().await?)
    }

    async fn unblock(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UnblockEmployeeRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.employee_id).await?;
        employee.unblock(&ctx, &mut tx).await?;
        Ok(tx.commit().await?)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateEmployeeRequest,
    ) -> Result<(), AppError> {
        let changes = employee_changes(
            body.name,
            body.phone_no,
            body.email,
            body.avatar_id,
            PermissionSelection {
                role_ids: body.role_ids.into_iter().map(|id| id.0).collect(),
                granted: body.granted_permissions,
                revoked: body.revoked_permissions,
            },
            body.all_branches_access,
            body.branch_ids,
        );
        let mut tx = self.db.begin().await?;
        let employee = employees::by_id(&ctx, &mut tx, body.id).await?;
        employee
            .with_new(&ctx, &mut tx, changes)
            .await?
            .save(&ctx, &mut tx)
            .await?;
        Ok(tx.commit().await?)
    }
}

/// Поля сотрудника из запроса создания или правки; [all_branches] — доступ ко всем филиалам, иначе к [branch_ids].
fn employee_changes(
    name: NonBlankName,
    phone_no: Option<String>,
    email: Option<String>,
    avatar_id: Option<athletica_core::ids::UploadId>,
    permissions: PermissionSelection,
    all_branches: bool,
    branch_ids: Vec<athletica_core::ids::BranchId>,
) -> EmployeeChanges {
    EmployeeChanges {
        name,
        phone_no,
        email,
        avatar_id,
        permissions,
        branches: if all_branches {
            BranchAccess::All
        } else {
            BranchAccess::Selected(branch_ids)
        },
    }
}

impl RolesApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<RoleListResponse, AppError> {
        let roles = roles::list(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(RoleListResponse {
            roles: roles
                .into_iter()
                .map(|role| RoleItem {
                    id: RawUuid(role.id),
                    name: role.name,
                    permissions: role.permissions,
                })
                .collect(),
        })
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateRoleRequest,
    ) -> Result<RoleItem, AppError> {
        let mut tx = self.db.begin().await?;
        Role::new(body.id.0, body.name.clone(), &body.permissions)
            .create(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(role_item(body.id, body.name, body.permissions))
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateRoleRequest,
    ) -> Result<RoleItem, AppError> {
        let mut tx = self.db.begin().await?;
        Role::new(body.id.0, body.name.clone(), &body.permissions)
            .update(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(role_item(body.id, body.name, body.permissions))
    }
}

/// Роль в ответе — права как в запросе, с повторами, как у Kotlin.
fn role_item(id: RawUuid, name: NonBlankName, permissions: Vec<UserPermission>) -> RoleItem {
    RoleItem {
        id,
        name: name.into(),
        permissions,
    }
}

impl ProfileApi for AppState {
    async fn get(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<AuthMeResponse, AppError> {
        read::profile::auth_me(&ctx, &mut *self.db.acquire().await?, self.demo).await
    }

    async fn change_password(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ChangePasswordRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        profile::change_password(&ctx, &mut tx, &body.old_password, &body.new_password).await?;
        Ok(tx.commit().await?)
    }

    async fn resend_email_confirmation(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<ResendEmailConfirmationResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let result =
            profile::resend_email_confirmation(&ctx, &mut tx, system_now(), &self.crm_public_url)
                .await?;
        tx.commit().await?;
        let (status, retry_after_seconds) = match result {
            ResendResult::Queued(seconds) => (ResendEmailStatus::Queued, seconds),
            ResendResult::AlreadyConfirmed => (ResendEmailStatus::AlreadyConfirmed, 0),
            ResendResult::RateLimited(seconds) => (ResendEmailStatus::RateLimited, seconds),
        };
        Ok(ResendEmailConfirmationResponse {
            status,
            retry_after_seconds,
        })
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateMeRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        profile::update_me(&ctx, &mut tx, body.name, body.avatar_id).await?;
        Ok(tx.commit().await?)
    }
}

impl UserDisplaySettingsApi for AppState {
    async fn get(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<DisplaySettings, AppError> {
        let stored = profile::display_settings(&ctx, &mut *self.db.acquire().await?).await?;
        display_settings(stored)
    }

    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DisplaySettings,
    ) -> Result<DisplaySettings, AppError> {
        let document = stored_display_settings(&body)?;
        let mut tx = self.db.begin().await?;
        profile::save_display_settings(&ctx, &mut tx, &document).await?;
        let stored = profile::display_settings(&ctx, &mut tx).await?;
        tx.commit().await?;
        display_settings(stored)
    }
}

/// Схема настроек из сохранённого документа [stored]; без документа — настройки по умолчанию.
fn display_settings(stored: Option<Value>) -> Result<DisplaySettings, AppError> {
    serde_json::from_value(stored.unwrap_or_else(|| serde_json::json!({})))
        .map_err(|err| AppError::Internal(err.into()))
}

/// Документ настроек [settings] для хранения — как `Json.encodeToString` Kotlin (`encodeDefaults = false`): поля со
/// значением по умолчанию не пишутся, поэтому смена умолчания модели доходит до всех, кто его не менял.
fn stored_display_settings(settings: &DisplaySettings) -> Result<Value, AppError> {
    let mut document = json_value(settings)?;
    without_defaults(&mut document, &json_value(&display_settings(None)?)?);
    for section in ["clients", "groups", "employees", "tasks"] {
        let views = document.pointer_mut(&format!("/{section}/savedViews"));
        for view in views.and_then(Value::as_array_mut).into_iter().flatten() {
            let defaults =
                element_defaults::<SavedViewSchema>(view, &["id", "name", "filterJson"])?;
            without_defaults(view, &defaults);
        }
    }
    let widgets = document.pointer_mut("/dashboard/widgets");
    for widget in widgets.and_then(Value::as_array_mut).into_iter().flatten() {
        let defaults = element_defaults::<DashboardWidget>(widget, &["type", "id"])?;
        without_defaults(widget, &defaults);
    }
    Ok(document)
}

/// Значения по умолчанию необязательных полей элемента списка [element] типа `T`: элемент из одних обязательных
/// полей [required] после разбора и записи, без самих обязательных полей.
fn element_defaults<T: Serialize + DeserializeOwned>(
    element: &Value,
    required: &[&str],
) -> Result<Value, AppError> {
    let minimal: Map<String, Value> = required
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), element.get(*key)?.clone())))
        .collect();
    let parsed: T = serde_json::from_value(Value::Object(minimal))
        .map_err(|err| AppError::Internal(err.into()))?;
    let mut defaults = json_value(&parsed)?;
    if let Some(fields) = defaults.as_object_mut() {
        fields.retain(|key, _| !required.contains(&key.as_str()));
    }
    Ok(defaults)
}

/// Убирает из объекта [value] поля, равные полям [defaults]; во вложенных объектах — так же.
fn without_defaults(value: &mut Value, defaults: &Value) {
    let (Some(fields), Some(defaults)) = (value.as_object_mut(), defaults.as_object()) else {
        return;
    };
    fields.retain(|key, field| match defaults.get(key) {
        Some(default) if default == field => false,
        Some(default) => {
            without_defaults(field, default);
            true
        }
        None => true,
    });
}

/// JSON-представление [value].
fn json_value(value: &impl Serialize) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|err| AppError::Internal(err.into()))
}

impl AuditApi for AppState {
    #[allow(clippy::too_many_arguments)]
    async fn log(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        page: i32,
        page_size: i32,
        action_type: Option<String>,
        user_id: Option<UserId>,
        entity_type: Option<String>,
        from: Option<String>,
        to: Option<String>,
    ) -> Result<AuditLogListResponse, AppError> {
        let query = AuditLogQuery {
            page,
            page_size,
            action_type,
            user_id,
            entity_type,
            from,
            to,
        };
        read::audit::audit_log(&ctx, &mut *self.db.acquire().await?, query).await
    }

    async fn log_users(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AuditLogUsersResponse, AppError> {
        let items = read::audit::audit_log_users(&ctx, &mut *self.db.acquire().await?).await?;
        Ok(AuditLogUsersResponse { items })
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции раздела по спеке — то, что nginx отправляет на Rust (`location`-ы раздела 2).
    const OPERATIONS: [(Method, &str); 28] = [
        (Method::GET, "/api/org/attendance-control"),
        (Method::POST, "/api/org/attendance-control/update"),
        (Method::GET, "/api/org/client-card"),
        (Method::POST, "/api/org/client-card/update"),
        (Method::GET, "/api/org/medical-certificates"),
        (Method::POST, "/api/org/medical-certificates/update"),
        (Method::GET, "/api/org/settings"),
        (Method::POST, "/api/org/settings/update"),
        (Method::POST, "/api/employees/block"),
        (Method::POST, "/api/employees/create"),
        (Method::GET, "/api/employees/detail"),
        (Method::GET, "/api/employees/list"),
        (Method::POST, "/api/employees/send-access"),
        (Method::GET, "/api/employees/sessions"),
        (Method::POST, "/api/employees/sessions/terminate"),
        (Method::POST, "/api/employees/unblock"),
        (Method::POST, "/api/employees/update"),
        (Method::GET, "/api/employees/roles"),
        (Method::POST, "/api/employees/roles/create"),
        (Method::POST, "/api/employees/roles/update"),
        (Method::GET, "/api/auth/me"),
        (Method::POST, "/api/auth/me/change-password"),
        (Method::POST, "/api/auth/me/resend-email-confirmation"),
        (Method::POST, "/api/auth/me/update"),
        (Method::GET, "/api/display-settings"),
        (Method::POST, "/api/display-settings/update"),
        (Method::GET, "/api/audit/log"),
        (Method::GET, "/api/audit/log/users"),
    ];

    async fn status(method: Method, path: &str) -> StatusCode {
        let config = Config::from_lookup(|_| None).unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        crate::app(Arc::new(AppState::new(&config, db).unwrap()))
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        for (method, path) in OPERATIONS {
            assert_eq!(
                status(method, path).await,
                StatusCode::UNAUTHORIZED,
                "{path}"
            );
        }
        assert_eq!(
            status(Method::POST, "/api/auth/login").await,
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn display_settings_are_stored_like_kotlin() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/kotlin_section2.json"
        );
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let cases = fixture["displaySettings"].as_array().unwrap();
        assert_eq!(cases.len(), 3);
        for case in cases {
            let settings: DisplaySettings = serde_json::from_value(case["input"].clone()).unwrap();
            let stored = stored_display_settings(&settings).unwrap();
            assert_eq!(stored, case["stored"], "{}", case["input"]);
            assert_eq!(display_settings(Some(stored)).unwrap(), settings);
        }
    }

    #[test]
    fn missing_display_settings_are_defaults() {
        let defaults = display_settings(None).unwrap();
        assert_eq!(
            display_settings(Some(serde_json::to_value(&defaults).unwrap())).unwrap(),
            defaults
        );
    }
}
