//! Роли сотрудников организации — аналог `Roles`/`DbRoles`. Создание и изменение — только владельцу
//! организации (`PERMISSION_DENIED`); аудита у ролей нет, как в Kotlin.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::permissions::UserPermission;
use athletica_core::values::NonBlankName;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::employees::require_manage_employees;

/// Роль: название и набор прав.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    /// Идентификатор роли.
    pub id: Uuid,
    /// Название роли.
    pub name: String,
    /// Права роли без повторов, в порядке выдачи.
    pub permissions: Vec<UserPermission>,
}

impl Role {
    /// Роль [id] с названием [name] и правами [permissions] (повторы отбрасываются).
    pub fn new(id: Uuid, name: NonBlankName, permissions: &[UserPermission]) -> Self {
        Self {
            id,
            name: name.into(),
            permissions: distinct(permissions),
        }
    }

    /// Создаёт роль в организации [ctx]; занятый идентификатор — `ROLE_ALREADY_EXISTS`.
    pub async fn create(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        require_manage_employees(ctx)?;
        sqlx::query("INSERT INTO roles (id, org_id, name) VALUES ($1, $2, $3)")
            .bind(self.id)
            .bind(ctx.org_id)
            .bind(&self.name)
            .execute(&mut *tx)
            .await
            .on_violation("roles_pkey", || {
                AppError::domain(
                    "ROLE_ALREADY_EXISTS",
                    "Роль с таким идентификатором уже существует",
                )
            })?;
        self.insert_permissions(tx).await
    }

    /// Переименовывает роль организации [ctx] и заменяет её права; чужая или несуществующая — `ROLE_NOT_FOUND`.
    pub async fn update(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        require_manage_employees(ctx)?;
        let updated = sqlx::query("UPDATE roles SET name = $3 WHERE id = $1 AND org_id = $2")
            .bind(self.id)
            .bind(ctx.org_id)
            .bind(&self.name)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        athletica_core::ensure!(updated > 0, "ROLE_NOT_FOUND", "Роль не найдена");
        sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
            .bind(self.id)
            .execute(&mut *tx)
            .await?;
        self.insert_permissions(tx).await
    }

    /// Записывает права роли.
    async fn insert_permissions(&self, tx: &mut PgConnection) -> Result<(), AppError> {
        for permission in &self.permissions {
            sqlx::query("INSERT INTO role_permissions (role_id, permission_key) VALUES ($1, $2)")
                .bind(self.id)
                .bind(permission_key(*permission))
                .execute(&mut *tx)
                .await?;
        }
        Ok(())
    }
}

/// Роли организации [ctx] в порядке выборки (как `groupBy` Kotlin).
pub async fn list(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Vec<Role>, AppError> {
    load(ctx, tx, None).await
}

/// Роли [ids] организации [ctx]; отсутствующие пропускаются, пустой [ids] — пустой список.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[Uuid],
) -> Result<Vec<Role>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    load(ctx, tx, Some(ids)).await
}

/// Роли организации [ctx], все или только [ids].
async fn load(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: Option<&[Uuid]>,
) -> Result<Vec<Role>, AppError> {
    let rows: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT r.id, r.name, rp.permission_key
         FROM roles r
         LEFT JOIN role_permissions rp ON rp.role_id = r.id
         WHERE r.org_id = $1 AND ($2::uuid[] IS NULL OR r.id = ANY($2))",
    )
    .bind(ctx.org_id)
    .bind(ids)
    .fetch_all(tx)
    .await?;
    let mut roles: Vec<Role> = Vec::new();
    for (id, name, key) in rows {
        let index = match roles.iter().position(|role| role.id == id) {
            Some(index) => index,
            None => {
                roles.push(Role {
                    id,
                    name,
                    permissions: Vec::new(),
                });
                roles.len() - 1
            }
        };
        if let Some(key) = key {
            let permission = serde_json::from_value(serde_json::Value::String(key))
                .map_err(|err| AppError::Internal(err.into()))?;
            if !roles[index].permissions.contains(&permission) {
                roles[index].permissions.push(permission);
            }
        }
    }
    Ok(roles)
}

/// Ключ права в БД — имя константы Kotlin (`CAN_VIEW_FINANCE`).
pub(crate) fn permission_key(permission: UserPermission) -> String {
    serde_json::to_value(permission)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// [items] без повторов, в порядке первого появления (`toSet()` Kotlin).
pub(crate) fn distinct<T: PartialEq + Copy>(items: &[T]) -> Vec<T> {
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        if !result.contains(item) {
            result.push(*item);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn owner_creates_updates_and_lists_roles() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.is_owner = true;
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = Uuid::now_v7();
        Role::new(
            id,
            name("Тренер"),
            &[
                UserPermission::CanViewAllTasks,
                UserPermission::CanViewAllTasks,
                UserPermission::CanManageTasks,
            ],
        )
        .create(&ctx, &mut tx)
        .await
        .unwrap();
        let empty = Uuid::now_v7();
        Role::new(empty, name("Пустая"), &[])
            .create(&ctx, &mut tx)
            .await
            .unwrap();

        let mut roles = list(&ctx, &mut tx).await.unwrap();
        roles.sort_by_key(|role| role.id);
        assert_eq!(roles.len(), 2);
        assert_eq!(roles[0].name, "Тренер");
        assert_eq!(roles[0].permissions.len(), 2);
        assert!(roles[1].permissions.is_empty());
        assert!(list(&other, &mut tx).await.unwrap().is_empty());

        Role::new(id, name("Старший"), &[UserPermission::CanUseAssistant])
            .update(&ctx, &mut tx)
            .await
            .unwrap();
        let updated = by_ids(&ctx, &mut tx, &[id]).await.unwrap();
        assert_eq!(updated[0].name, "Старший");
        assert_eq!(
            updated[0].permissions,
            vec![UserPermission::CanUseAssistant]
        );

        let error = Role::new(id, name("Дубль"), &[])
            .create(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ROLE_ALREADY_EXISTS");
    }

    #[tokio::test]
    async fn only_owner_manages_roles_and_foreign_role_is_not_found() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut owner = db.ctx().await.unwrap();
        owner.employee.is_owner = true;
        let mut tx = db.pool.begin().await.unwrap();
        let error = Role::new(Uuid::now_v7(), name("Роль"), &[])
            .create(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        let id = Uuid::now_v7();
        Role::new(id, name("Роль"), &[])
            .create(&owner, &mut tx)
            .await
            .unwrap();
        let mut stranger = owner.clone();
        stranger.employee.is_owner = false;
        let error = Role::new(id, name("Чужая"), &[])
            .update(&stranger, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        let error = Role::new(Uuid::now_v7(), name("Роль"), &[])
            .update(&owner, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ROLE_NOT_FOUND");
    }
}
