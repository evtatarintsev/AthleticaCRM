//! Раздел 5 «Финансы», абонементы — реализация `MembershipsApi` (аналог `routes/MembershipsRoutes.kt`).
//!
//! Команды меняют агрегат `domain::memberships`; выдача оформляет продажу (`domain::sales`) и, если передана
//! оплата, принимает её (`domain::client_payments::pay`) в одной транзакции. «Сегодня» — дата момента `Clock` в
//! поясе организации. Список собирается из агрегатов и проекции оплаты продаж, история и неоплаченные занятия —
//! проекции `read::memberships`. Прав, кроме финансовых у оплаты, Kotlin не проверяет: достаточно токена сотрудника.

use std::sync::Arc;

use api::generated::memberships::{MembershipsApi, memberships_routes};
use api::generated::models::{
    CloseMembershipRequest, ExtendMembershipRequest, FreezeMembershipRequest,
    IssueMembershipRequest, MembershipFreezeSchema, MembershipGroupSchema,
    MembershipHistoryRequest, MembershipHistoryResponse, MembershipListRequest,
    MembershipListResponse, MembershipSaleSchema, MembershipSchema, MembershipStateSchema,
    MembershipStateSchemaActive, MembershipStateSchemaClosed, MembershipStateSchemaInactive,
    MembershipStateSchemaRevoked, RepayDebtRequest, RevokeMembershipRequest,
    UnfreezeMembershipRequest, UnpaidSessionsRequest, UnpaidSessionsResponse,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::ActivationMode;
use athletica_core::errors::AppError;
use athletica_core::ids::SaleId;
use athletica_core::time::LocalDate;
use axum::Router;
use domain::client_payments::{self, Payment};
use domain::ledger::Ledger;
use domain::memberships::{self, Activation, IssueParams, Membership, MembershipDuration};
use i18n::memberships::MEMBERSHIP_ACTIVATION_DATE_REQUIRED;
use jiff::civil::Date;

use crate::state::AppState;

/// Маршруты абонементов над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    memberships_routes(state.clone(), state.clone())
}

impl MembershipsApi for AppState {
    async fn close(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CloseMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        memberships::by_id((&ctx).into(), &mut tx, body.membership_id)
            .await?
            .close_manually((&ctx).into(), &mut tx, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn extend(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ExtendMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        memberships::by_id((&ctx).into(), &mut tx, body.membership_id)
            .await?
            .extend_manually((&ctx).into(), &mut tx, body.end_date.0, &body.reason, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn freeze(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: FreezeMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        memberships::by_id((&ctx).into(), &mut tx, body.membership_id)
            .await?
            .freeze_manually(
                (&ctx).into(),
                &mut tx,
                body.start_date.0,
                body.end_date.0,
                &body.reason,
                today,
            )
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn history(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MembershipHistoryRequest,
    ) -> Result<MembershipHistoryResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::memberships::history(&ctx, &mut conn, body.membership_id).await
    }

    async fn issue(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: IssueMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let now = self.clock.now();
        let today = domain::org::today(&ctx, &mut tx, now).await?;
        let sale_id = SaleId::generate();
        let activation = activation(&ctx, &body)?;
        let ledger = Ledger::new(now);
        let params = IssueParams {
            id: body.id,
            client_id: body.client_id,
            tariff_plan_id: body.tariff_plan_id,
            name: body.name,
            sessions: body.sessions,
            group_ids: body.group_ids,
            duration: MembershipDuration {
                value: body.duration_value.get(),
                unit: body.duration_unit,
            },
            price: body.price,
            activation,
            close_mode: body.close_mode,
            issued_on: today,
        };
        memberships::issue(&ctx, &mut tx, &ledger, params, sale_id).await?;
        if let Some(payment) = body.payment {
            let payment = Payment {
                cash: payment
                    .cash
                    .into_iter()
                    .map(|it| (it.cash_account_id, it.amount))
                    .collect(),
                from_advance: payment.from_advance,
            };
            client_payments::pay(
                &ctx,
                &mut tx,
                &ledger,
                Some(sale_id),
                body.client_id,
                &payment,
                today,
                None,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MembershipListRequest,
    ) -> Result<MembershipListResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        let sales = read::memberships::sales_by_client(&ctx, &mut tx, body.client_id).await?;
        let memberships = memberships::for_client(&ctx, &mut tx, body.client_id)
            .await?
            .into_iter()
            .map(|it| {
                let sale = sales.get(&it.terms().id).cloned().ok_or_else(|| {
                    AppError::Internal(anyhow::anyhow!("Абонемент {} без продажи", it.terms().id))
                })?;
                Ok(schema(it, today, sale))
            })
            .collect::<Result<_, AppError>>()?;
        tx.commit().await?;
        Ok(MembershipListResponse { memberships })
    }

    async fn repay_debt(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: RepayDebtRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        memberships::repay_debt(&ctx, &mut tx, body.membership_id, &body.session_ids, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn revoke(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: RevokeMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        memberships::by_id((&ctx).into(), &mut tx, body.membership_id)
            .await?
            .revoke_manually((&ctx).into(), &mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn unfreeze(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UnfreezeMembershipRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        memberships::by_id((&ctx).into(), &mut tx, body.membership_id)
            .await?
            .unfreeze_manually((&ctx).into(), &mut tx, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn unpaid_sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UnpaidSessionsRequest,
    ) -> Result<UnpaidSessionsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::memberships::unpaid_sessions(&ctx, &mut conn, body.membership_id).await
    }
}

/// Режим активации запроса (`IssueMembershipRequest.activation`); «с даты» без даты — `ACTIVATION_DATE_REQUIRED`.
fn activation(ctx: &EmployeeCtx, body: &IssueMembershipRequest) -> Result<Activation, AppError> {
    Ok(match body.activation_mode {
        ActivationMode::Immediate => Activation::Immediate,
        ActivationMode::OnDate => {
            let date = athletica_core::ensure_some!(
                body.activate_on,
                "ACTIVATION_DATE_REQUIRED",
                MEMBERSHIP_ACTIVATION_DATE_REQUIRED.get(ctx.lang)
            );
            Activation::OnDate(date.0)
        }
        ActivationMode::OnFirstVisit => {
            Activation::OnFirstVisit(body.activation_deadline.map(|it| it.0))
        }
    })
}

/// Схема абонемента [membership] со свойствами на дату [today] и оплатой [sale] (`toSchema`).
fn schema(membership: Membership, today: Date, sale: MembershipSaleSchema) -> MembershipSchema {
    let terms = membership.terms().clone();
    let state = match membership {
        Membership::Inactive(_) => MembershipStateSchema::Inactive(MembershipStateSchemaInactive {
            activate_on: terms.activation.activate_on().map(LocalDate),
        }),
        Membership::Active(active) => {
            let status = active.status_at(today);
            let freeze = active.freeze_at(today).and_then(|it| {
                it.status_at(today).map(|status| MembershipFreezeSchema {
                    start_date: LocalDate(it.start),
                    end_date: LocalDate(it.end),
                    reason: it.reason.clone(),
                    frozen_by: it.frozen_by,
                    status,
                })
            });
            MembershipStateSchema::Active(MembershipStateSchemaActive {
                start_date: LocalDate(active.start_date),
                end_date: LocalDate(active.end_date),
                term_position: status.term_position,
                ending_soon: status.ending_soon,
                close_pending: status.close_pending,
                freeze,
            })
        }
        Membership::Closed(closed) => MembershipStateSchema::Closed(MembershipStateSchemaClosed {
            start_date: LocalDate(closed.start_date),
            end_date: LocalDate(closed.end_date),
            closed_on: LocalDate(closed.closed_on),
            reason: closed.close_reason,
        }),
        Membership::Revoked(revoked) => {
            MembershipStateSchema::Revoked(MembershipStateSchemaRevoked {
                start_date: revoked.start_date.map(LocalDate),
                end_date: revoked.end_date.map(LocalDate),
            })
        }
    };
    MembershipSchema {
        id: terms.id,
        name: terms.name,
        tariff_plan_id: terms.tariff_plan_id,
        sessions_total: terms.sessions_total,
        sessions_remaining: terms.sessions_remaining,
        duration_value: terms.duration.value,
        duration_unit: terms.duration.unit,
        price: terms.price,
        activation_mode: terms.activation.mode(),
        activation_deadline: terms.activation.deadline().map(LocalDate),
        close_mode: terms.close_mode,
        issued_on: LocalDate(terms.issued_on),
        groups: terms
            .groups
            .into_iter()
            .map(|it| MembershipGroupSchema {
                id: it.id,
                name: it.name,
            })
            .collect(),
        state,
        sale,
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

    /// Все операции `MembershipsApi` по спеке.
    const OPERATIONS: [&str; 10] = [
        "/api/memberships/close",
        "/api/memberships/extend",
        "/api/memberships/freeze",
        "/api/memberships/history",
        "/api/memberships/issue",
        "/api/memberships/list",
        "/api/memberships/repay-debt",
        "/api/memberships/revoke",
        "/api/memberships/unfreeze",
        "/api/memberships/unpaid-sessions",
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
}
