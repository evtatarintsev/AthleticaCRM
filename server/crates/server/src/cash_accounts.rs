//! Раздел 5 «Финансы», кассы и статьи ДДС — реализации `CashAccountsApi` и `CashArticlesApi` (аналог
//! `cashAccountsApi`/`cashArticlesApi` в `routes/FinanceRoutes.kt`).
//!
//! Команды — справочники `domain::cash_accounts` (начальный остаток кассы пишет книга на момент `Clock`), списки —
//! проекции `read::cash_accounts`.

use std::sync::Arc;

use api::generated::cash_accounts::{CashAccountsApi, cash_accounts_routes};
use api::generated::cash_articles::{CashArticlesApi, cash_articles_routes};
use api::generated::models::{
    ArchiveCashAccountRequest, ArchiveCashArticleRequest, CashAccountBalancesResponse,
    CashArticlesResponse, SaveCashAccountRequest, SaveCashArticleRequest,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use domain::cash_accounts::{self, SaveCashAccount};
use domain::ledger::Ledger;

use crate::state::AppState;

/// Маршруты касс и статей над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    cash_accounts_routes(state.clone(), state.clone())
        .merge(cash_articles_routes(state.clone(), state.clone()))
}

impl CashAccountsApi for AppState {
    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<CashAccountBalancesResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::cash_accounts::balances(&ctx, &mut conn).await
    }

    async fn archive(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ArchiveCashAccountRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        cash_accounts::archive(&ctx, &mut tx, body.id, body.archived).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn save(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SaveCashAccountRequest,
    ) -> Result<(), AppError> {
        let account = SaveCashAccount {
            id: body.id,
            name: body.name,
            kind: body.kind,
            branch_id: body.branch_id,
            opening_balance: body.opening_balance,
            opening_on: body.opening_on.map(|it| it.0),
        };
        let mut tx = self.db.begin().await?;
        let ledger = Ledger::new(self.clock.now());
        cash_accounts::save(&ctx, &mut tx, &ledger, &account).await?;
        tx.commit().await?;
        Ok(())
    }
}

impl CashArticlesApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<CashArticlesResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::cash_accounts::articles(&ctx, &mut conn).await
    }

    async fn archive(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ArchiveCashArticleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        cash_accounts::archive_article(&ctx, &mut tx, body.id, body.archived).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn save(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SaveCashArticleRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        cash_accounts::save_article(
            &ctx,
            &mut tx,
            body.id,
            &body.name,
            body.direction,
            body.parent_id,
            body.is_group,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::BranchAccess;
    use athletica_core::enums::{CashAccountKind, CashDirection};
    use athletica_core::ids::{BranchId, CashAccountId, CashArticleId};
    use athletica_core::money::{Currency, Money};
    use athletica_core::permissions::UserPermission;
    use athletica_core::time::LocalDate;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use domain::testing::{FinanceFixture, MembershipFixture};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `CashAccountsApi` и `CashArticlesApi` по спеке.
    const OPERATIONS: [&str; 6] = [
        "/api/finance/cash-accounts",
        "/api/finance/cash-accounts/archive",
        "/api/finance/cash-accounts/save",
        "/api/finance/cash-articles",
        "/api/finance/cash-articles/archive",
        "/api/finance/cash-articles/save",
    ];

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let state = Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap());
        for path in OPERATIONS {
            let request = Request::builder()
                .method(Method::POST)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let response = crate::app(state.clone()).oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    /// Часы, стоящие на одном моменте.
    struct FixedClock(jiff::Timestamp);

    impl athletica_core::clock::Clock for FixedClock {
        fn now(&self) -> jiff::Timestamp {
            self.0
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Состояние сервера на базе фикстуры [p] с часами на полдень дня операций.
    fn state(p: &FinanceFixture) -> AppState {
        AppState {
            clock: Arc::new(FixedClock(
                MembershipFixture::noon(FinanceFixture::today()).unwrap(),
            )),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), p.f.db.pool.clone()).unwrap()
        }
    }

    fn save_request(id: CashAccountId, name: &str) -> SaveCashAccountRequest {
        SaveCashAccountRequest {
            id,
            name: name.into(),
            kind: CashAccountKind::Cash,
            branch_id: None,
            opening_balance: None,
            opening_on: None,
        }
    }

    /// Кассы с остатками: остаток — сумма проводок по счёту кассы, итог — по видимым кассам, архивные в конце;
    /// касса недоступного филиала и касса чужой организации не видны; читать может любое финансовое право
    /// («касса чужого филиала скрыта во всех проекциях …», `FinanceTest`).
    #[tokio::test]
    async fn balances_by_access_and_organization() {
        let p = FinanceFixture::new().await.unwrap();
        let state = state(&p);
        let ctx = &p.f.ctx;
        sqlx::query(
            "UPDATE cash_accounts SET name = CASE WHEN id = $1 THEN 'Cash' ELSE 'Bank' END
             WHERE id IN ($1, $2)",
        )
        .bind(p.cash)
        .bind(p.bank)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
        let north = BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
            .bind(north)
            .bind(ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let safe = CashAccountId::generate();
        let north_cash = CashAccountId::generate();
        for (id, name, branch, opening) in [
            (safe, "Safe", Some(p.f.branch_id), rub(15_000)),
            (north_cash, "North cash", Some(north), rub(5_000)),
        ] {
            let request = SaveCashAccountRequest {
                branch_id: branch,
                opening_balance: Some(opening),
                opening_on: Some(LocalDate(FinanceFixture::today())),
                ..save_request(id, name)
            };
            CashAccountsApi::save(&state, &mut call(), ctx.clone(), request)
                .await
                .unwrap();
        }
        let archive = ArchiveCashAccountRequest {
            id: p.bank,
            archived: true,
        };
        CashAccountsApi::archive(&state, &mut call(), ctx.clone(), archive)
            .await
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        p.cash_account(other.org_id, None).await.unwrap();

        let all = CashAccountsApi::list(&state, &mut call(), ctx.clone())
            .await
            .unwrap();
        let rows: Vec<_> = all
            .accounts
            .iter()
            .map(|it| (it.name.as_str(), it.archived, it.balance))
            .collect();
        assert_eq!(
            rows,
            [
                ("Cash", false, rub(0)),
                ("North cash", false, rub(5_000)),
                ("Safe", false, rub(15_000)),
                ("Bank", true, rub(0)),
            ]
        );
        assert_eq!(all.total, rub(20_000));
        assert_eq!(all.accounts[2].branch_id, Some(p.f.branch_id));
        assert_eq!(all.accounts[2].kind, CashAccountKind::Cash);

        sqlx::query(
            "UPDATE employees SET is_owner = false, all_branches_access = false WHERE id = $1",
        )
        .bind(ctx.employee.id)
        .execute(&p.f.db.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO employee_branches (employee_id, branch_id) VALUES ($1, $2)")
            .bind(ctx.employee.id)
            .bind(p.f.branch_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let mut cashier = ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        cashier.employee.available_branches = BranchAccess::Selected(vec![p.f.branch_id]);
        let visible = CashAccountsApi::list(&state, &mut call(), cashier.clone())
            .await
            .unwrap();
        assert!(visible.accounts.iter().all(|it| it.id != north_cash));
        assert_eq!(visible.accounts.len(), 3);
        assert_eq!(visible.total, rub(15_000));

        let mut coach = cashier;
        coach.employee.permissions.granted.clear();
        let denied = CashAccountsApi::list(&state, &mut call(), coach)
            .await
            .unwrap_err();
        assert_eq!(denied.code(), "PERMISSION_DENIED");
    }

    /// Статьи: по направлению, действующие раньше архивных, по названию; группа и системный код в ответе; статьи
    /// чужой организации не видны.
    #[tokio::test]
    async fn articles_of_organization_in_order() {
        let p = FinanceFixture::new().await.unwrap();
        let state = state(&p);
        let ctx = &p.f.ctx;
        let group = CashArticleId::generate();
        let child = CashArticleId::generate();
        for (id, name, parent, is_group) in [
            (group, "Офис", None, true),
            (child, "Канцелярия", Some(group), false),
        ] {
            let request = SaveCashArticleRequest {
                id,
                name: name.into(),
                direction: CashDirection::Expense,
                parent_id: parent,
                is_group,
            };
            CashArticlesApi::save(&state, &mut call(), ctx.clone(), request)
                .await
                .unwrap();
        }
        let archive = ArchiveCashArticleRequest {
            id: p.rent,
            archived: true,
        };
        CashArticlesApi::archive(&state, &mut call(), ctx.clone(), archive)
            .await
            .unwrap();
        let (other, _) = p.f.other_org().await.unwrap();
        p.article(other.org_id, "Чужая", "expense").await.unwrap();

        let articles = CashArticlesApi::list(&state, &mut call(), ctx.clone())
            .await
            .unwrap()
            .articles;
        let rows: Vec<_> = articles
            .iter()
            .map(|it| (it.name.as_str(), it.direction, it.archived))
            .collect();
        assert_eq!(
            rows,
            [
                ("Возвраты клиентам", CashDirection::Expense, false),
                ("Канцелярия", CashDirection::Expense, false),
                ("Офис", CashDirection::Expense, false),
                ("Аренда", CashDirection::Expense, true),
                ("Поступления от клиентов", CashDirection::Income, false),
                ("Прочие доходы", CashDirection::Income, false),
            ]
        );
        assert_eq!(articles[1].parent_id, Some(group));
        assert!(articles[2].is_group);
        assert_eq!(articles[0].system_code.as_deref(), Some("client_refunds"));

        let mut coach = ctx.clone();
        coach.employee.is_owner = false;
        let denied = CashArticlesApi::list(&state, &mut call(), coach)
            .await
            .unwrap_err();
        assert_eq!(denied.code(), "PERMISSION_DENIED");
    }
}
