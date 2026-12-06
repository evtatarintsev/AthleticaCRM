//! Баланс организации — реализация `OrgBalanceApi` (аналог `routes/OrgBalanceRoutes.kt`): проекция
//! `read::org_balance`, без кэша (design.md, D18).

use std::sync::Arc;

use api::generated::models::OrgBalanceDetailResponse;
use api::generated::org_balance::{OrgBalanceApi, org_balance_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;

use crate::state::AppState;

/// Маршруты баланса организации над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    org_balance_routes(state.clone(), state.clone())
}

impl OrgBalanceApi for AppState {
    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<OrgBalanceDetailResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::org_balance::detail(&ctx, &mut conn).await
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::OrgBalanceOperationType;
    use athletica_core::ids::OrgId;
    use athletica_core::money::{Currency, Money};
    use athletica_core::permissions::UserPermission;
    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    #[tokio::test]
    async fn detail_is_routed_and_needs_employee_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let state = Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap());
        let request = Request::builder()
            .method(Method::GET)
            .uri("/api/org-balance/detail")
            .body(Body::empty())
            .unwrap();
        let response = crate::app(state).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    /// Пишет в журнал организации [org] операцию [amount] (копейки) типа [kind] в момент [at].
    async fn journal(db: &TestDb, org: OrgId, amount: i64, after: i64, kind: &str, at: &str) {
        sqlx::query(
            "INSERT INTO org_balance_journal (org_id, amount, balance_after, operation_type, description, created_at)
             VALUES ($1, $2::numeric / 100, $3::numeric / 100, $4::org_balance_operation_type, $4, $5::timestamptz)",
        )
        .bind(org)
        .bind(amount)
        .bind(after)
        .bind(kind)
        .bind(at)
        .execute(&db.pool)
        .await
        .unwrap();
    }

    /// Баланс — сумма журнала своей организации, журнал от новых к старым, запись журнала прямым SQL видна
    /// следующему запросу (кэша нет, D18); без права `CAN_MANAGE_ORG_BALANCE` — отказ.
    #[tokio::test]
    async fn detail_sums_own_journal_newest_first() {
        let db = TestDb::new().await.unwrap();
        let mut ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let state =
            AppState::new(&Config::from_lookup(|_| None).unwrap(), db.pool.clone()).unwrap();
        let call = || Call::new(Request::new(Body::empty())).0;
        journal(
            &db,
            ctx.org_id,
            150_000,
            150_000,
            "admin_credit",
            "2026-01-01T10:00:00Z",
        )
        .await;
        journal(
            &db,
            other.org_id,
            999_900,
            999_900,
            "admin_credit",
            "2026-01-01T11:00:00Z",
        )
        .await;
        journal(
            &db,
            ctx.org_id,
            -500,
            149_500,
            "login_verification",
            "2026-01-02T10:00:00Z",
        )
        .await;

        let denied = state.detail(&mut call(), ctx.clone()).await.unwrap_err();
        assert_eq!(denied.code(), "PERMISSION_DENIED");
        ctx.employee
            .permissions
            .granted
            .insert(UserPermission::CanManageOrgBalance);
        let detail = state.detail(&mut call(), ctx.clone()).await.unwrap();
        let rub = |minor| Money::new(minor, Currency::Rub);
        assert_eq!(detail.total_amount, rub(149_500));
        let history: Vec<_> = detail
            .history
            .iter()
            .map(|it| {
                (
                    it.amount,
                    it.balance_after,
                    it.operation_type,
                    it.description.as_str(),
                )
            })
            .collect();
        assert_eq!(
            history,
            [
                (
                    rub(-500),
                    rub(149_500),
                    OrgBalanceOperationType::LoginVerification,
                    "login_verification"
                ),
                (
                    rub(150_000),
                    rub(150_000),
                    OrgBalanceOperationType::AdminCredit,
                    "admin_credit"
                ),
            ]
        );
        assert_eq!(
            detail.history[1].created_at.to_string(),
            "2026-01-01T10:00:00Z"
        );

        journal(
            &db,
            ctx.org_id,
            100,
            149_600,
            "bonus",
            "2026-01-03T10:00:00Z",
        )
        .await;
        let fresh = state.detail(&mut call(), ctx).await.unwrap();
        assert_eq!(fresh.total_amount, rub(149_600));
    }
}
