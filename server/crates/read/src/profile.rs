//! Данные текущего пользователя для `/auth/me` — аналог `read/auth/profile()` и сборки ответа в
//! `ProfileRoutes.get`: профиль, организация с балансом (только с правом на баланс), права, ожидание
//! подтверждения email.

use api::generated::models::{AuthMeResponse, BranchDetailResponse, OrgInfo};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{BranchId, EmployeeId, UploadId, UserId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use i18n::org::ORG_NOT_FOUND;
use rust_decimal::Decimal;
use sqlx::PgConnection;

/// Профиль активного сотрудника пользователя в текущем филиале.
#[derive(sqlx::FromRow)]
struct ProfileRow {
    /// Пользователь.
    id: UserId,
    /// Логин.
    login: String,
    /// Сотрудник.
    employee_id: EmployeeId,
    /// Имя сотрудника.
    name: String,
    /// Аватар.
    avatar_id: Option<UploadId>,
    /// Текущий филиал.
    branch_id: BranchId,
    /// Название текущего филиала.
    branch_name: Option<String>,
}

/// Ответ `/auth/me` для пользователя [ctx]; [demo] — признак демо-режима экземпляра. Нет активного сотрудника
/// в филиале токена — `USER_NOT_FOUND`, нет организации — `ORG_NOT_FOUND`.
pub async fn auth_me(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    demo: bool,
) -> Result<AuthMeResponse, AppError> {
    let profile: Option<ProfileRow> = sqlx::query_as(
        "SELECT u.id, u.login, e.id AS employee_id, e.name, e.avatar_id,
                b.id AS branch_id, b.name AS branch_name
         FROM users u
         JOIN employees e ON e.user_id = u.id AND e.org_id = $2
         JOIN branches b ON b.id = $3 AND b.org_id = e.org_id
         WHERE u.id = $1 AND (e.user_id IS NOT NULL AND e.blocked_at IS NULL)",
    )
    .bind(ctx.user_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    let profile = athletica_core::ensure_some!(
        profile,
        "USER_NOT_FOUND",
        format!("User with id='{}' not found", ctx.user_id)
    );
    let balance = if ctx.has_permission(UserPermission::CanManageOrgBalance) {
        let total: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount), 0) FROM org_balance_journal WHERE org_id = $1",
        )
        .bind(ctx.org_id)
        .fetch_one(&mut *conn)
        .await?;
        Some(Money::from_db(total, ctx.currency)?)
    } else {
        None
    };
    let org: Option<(String, String)> =
        sqlx::query_as("SELECT name, timezone FROM organizations WHERE id = $1")
            .bind(ctx.org_id)
            .fetch_optional(&mut *conn)
            .await?;
    let (org_name, timezone) =
        athletica_core::ensure_some!(org, "ORG_NOT_FOUND", ORG_NOT_FOUND.get(ctx.lang));
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM user_email_verifications WHERE user_id = $1 AND verified_at IS NULL)",
    )
    .bind(profile.id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(AuthMeResponse {
        id: profile.id,
        employee_id: profile.employee_id,
        username: profile.login,
        name: profile.name,
        avatar_id: profile.avatar_id,
        org_info: OrgInfo {
            name: org_name,
            balance,
            timezone,
        },
        current_branch: BranchDetailResponse {
            id: profile.branch_id,
            name: profile.branch_name.unwrap_or_default(),
        },
        permissions: UserPermission::ALL
            .into_iter()
            .filter(|permission| ctx.has_permission(*permission))
            .collect(),
        email_verification_pending: pending,
        demo,
        is_owner: ctx.employee.is_owner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::auth::EmployeeRole;
    use athletica_core::testing::TestDb;

    #[tokio::test]
    async fn owner_sees_balance_and_all_permissions() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.is_owner = true;
        db.insert_employee(&ctx).await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO org_balance_journal (org_id, amount, balance_after, operation_type, description)
             VALUES ($1, 100.50, 100.50, 'admin_credit', ''), ($1, -0.25, 100.25, 'admin_debit', '')",
        )
        .bind(ctx.org_id)
        .execute(&db.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO user_email_verifications (user_id, org_id, email, token_hash, expires_at, last_sent_at)
             VALUES ($1, $2, 'a@b.c', 'h', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
        )
        .bind(ctx.user_id)
        .bind(ctx.org_id)
        .execute(&db.pool)
        .await
        .unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        let me = auth_me(&ctx, &mut conn, true).await.unwrap();
        assert_eq!(me.employee_id, ctx.employee.id);
        assert_eq!(me.current_branch.name, "Центр");
        assert_eq!(me.org_info.balance, Some(Money::new(10_025, ctx.currency)));
        assert_eq!(me.permissions, UserPermission::ALL.to_vec());
        assert!(me.email_verification_pending && me.demo && me.is_owner);
    }

    #[tokio::test]
    async fn employee_sees_role_permissions_without_balance() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.permissions.roles.push(EmployeeRole {
            id: uuid::Uuid::now_v7(),
            name: "Тренер".into(),
            permissions: vec![
                UserPermission::CanUseAssistant,
                UserPermission::CanViewReports,
            ],
        });
        db.insert_employee(&ctx).await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let mut conn = db.pool.acquire().await.unwrap();
        let me = auth_me(&ctx, &mut conn, false).await.unwrap();
        assert_eq!(me.org_info.balance, None);
        assert_eq!(
            me.permissions,
            vec![
                UserPermission::CanViewReports,
                UserPermission::CanUseAssistant
            ]
        );
        assert!(!me.email_verification_pending);

        sqlx::query("UPDATE employees SET blocked_at = '2026-01-01T00:00:00Z' WHERE id = $1")
            .bind(ctx.employee.id)
            .execute(&db.pool)
            .await
            .unwrap();
        let error = auth_me(&ctx, &mut conn, false).await.unwrap_err();
        assert_eq!(error.code(), "USER_NOT_FOUND");
    }
}
