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
use domain::client_payments;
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
            let payment = crate::sales::payment(payment);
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
        read::memberships::unpaid_sessions((&ctx).into(), &mut conn, body.membership_id).await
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

    use api::generated::models::{
        CashPaymentInput, MembershipEventSchema, MembershipEventSchemaExtended,
        MembershipEventSchemaFrozen, MembershipEventSchemaUnfrozen, PaymentInput,
    };
    use athletica_core::enums::{CloseMode, DurationUnit, SalePaymentState, UnfreezeReason};
    use athletica_core::ids::{CashAccountId, ClientId, GroupId, MembershipId, SessionId};
    use athletica_core::money::{Currency, Money};
    use athletica_core::values::PositiveInt;
    use domain::testing::MembershipFixture;
    use jiff::civil::date;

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

    /// Часы, стоящие на одном моменте.
    struct FixedClock(jiff::Timestamp);

    impl athletica_core::clock::Clock for FixedClock {
        fn now(&self) -> jiff::Timestamp {
            self.0
        }
    }

    /// Пустой вызов обработчика.
    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    /// Состояние сервера на базе фикстуры [f] с часами на полдень [day].
    fn state_at(f: &MembershipFixture, day: Date) -> AppState {
        AppState {
            clock: Arc::new(FixedClock(MembershipFixture::noon(day).unwrap())),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), f.db.pool.clone()).unwrap()
        }
    }

    /// Запрос выдачи «8 занятий» на месяц за 4 000 ₽ клиенту [client] в группу [group] с оплатой [payment].
    fn issue_request(
        client: ClientId,
        group: GroupId,
        payment: Option<PaymentInput>,
    ) -> IssueMembershipRequest {
        IssueMembershipRequest {
            id: MembershipId::generate(),
            client_id: client,
            tariff_plan_id: None,
            name: "8 занятий".into(),
            sessions: Some(PositiveInt::try_from(8).unwrap()),
            group_ids: vec![group],
            duration_value: PositiveInt::try_from(1).unwrap(),
            duration_unit: DurationUnit::Months,
            price: Money::new(400_000, Currency::Rub),
            activation_mode: ActivationMode::Immediate,
            activate_on: None,
            activation_deadline: None,
            close_mode: CloseMode::Manual,
            payment,
        }
    }

    #[test]
    fn issue_contract_rejects_on_expiry_close_mode() {
        let request = issue_request(ClientId::generate(), GroupId::generate(), None);
        let mut body = serde_json::to_value(request).unwrap();
        for mode in ["MANUAL", "ON_LAST_SESSION"] {
            body["closeMode"] = serde_json::json!(mode);
            assert!(api::support::from_json::<IssueMembershipRequest>(body.clone()).is_ok());
        }
        body["closeMode"] = serde_json::json!("ON_EXPIRY");
        assert!(matches!(
            api::support::from_json::<IssueMembershipRequest>(body),
            Err(AppError::InvalidRequest(_))
        ));
    }

    #[tokio::test]
    async fn issue_with_payment_then_list_history_and_unpaid_sessions() {
        let f = MembershipFixture::new().await.unwrap();
        let cash = CashAccountId::generate();
        sqlx::query(
            "INSERT INTO cash_accounts (id, org_id, name, kind) VALUES ($1, $2, 'Касса', 'cash')",
        )
        .bind(cash)
        .bind(f.ctx.org_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO cash_articles (org_id, name, direction, system_code)
             VALUES ($1, 'Поступления от клиентов', 'income', 'client_receipts')",
        )
        .bind(f.ctx.org_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let client = f.client().await.unwrap();
        let state = state_at(&f, date(2026, 11, 1));
        let payment = PaymentInput {
            cash: vec![CashPaymentInput {
                cash_account_id: cash,
                amount: Money::new(150_000, Currency::Rub),
            }],
            from_advance: None,
        };
        let request = issue_request(client, f.group_id, Some(payment));
        let id = request.id;

        state
            .issue(&mut call(), f.ctx.clone(), request)
            .await
            .unwrap();
        state
            .freeze(
                &mut call(),
                f.ctx.clone(),
                FreezeMembershipRequest {
                    membership_id: id,
                    start_date: LocalDate(date(2026, 11, 10)),
                    end_date: LocalDate(date(2026, 11, 20)),
                    reason: "отпуск".into(),
                },
            )
            .await
            .unwrap();
        state
            .unfreeze(
                &mut call(),
                f.ctx.clone(),
                UnfreezeMembershipRequest { membership_id: id },
            )
            .await
            .unwrap();
        state
            .extend(
                &mut call(),
                f.ctx.clone(),
                ExtendMembershipRequest {
                    membership_id: id,
                    end_date: LocalDate(date(2026, 12, 15)),
                    reason: "  перенос сборов  ".into(),
                },
            )
            .await
            .unwrap();
        let session = f.session(date(2026, 11, 1)).await.unwrap();
        f.mark(session, client, Some("present")).await.unwrap();

        let list = state
            .list(
                &mut call(),
                f.ctx.clone(),
                MembershipListRequest { client_id: client },
            )
            .await
            .unwrap();
        let [membership] = list.memberships.as_slice() else {
            panic!("ожидался один абонемент: {list:?}");
        };
        assert_eq!(membership.id, id);
        assert_eq!(membership.sale.paid, Money::new(150_000, Currency::Rub));
        assert_eq!(membership.sale.debt, Money::new(250_000, Currency::Rub));
        assert_eq!(membership.sale.payment_state, SalePaymentState::Partial);
        let MembershipStateSchema::Active(active) = &membership.state else {
            panic!("ожидался активный абонемент: {membership:?}");
        };
        assert_eq!(active.start_date, LocalDate(date(2026, 11, 1)));
        assert_eq!(active.end_date, LocalDate(date(2026, 12, 15)));

        let history = state
            .history(
                &mut call(),
                f.ctx.clone(),
                MembershipHistoryRequest { membership_id: id },
            )
            .await
            .unwrap();
        let events: Vec<MembershipEventSchema> =
            history.entries.iter().map(|it| it.event.clone()).collect();
        assert_eq!(
            events[..3],
            [
                MembershipEventSchema::Extended(MembershipEventSchemaExtended {
                    previous_end_date: LocalDate(date(2026, 11, 30)),
                    end_date: LocalDate(date(2026, 12, 15)),
                    reason: "перенос сборов".into(),
                }),
                MembershipEventSchema::Unfrozen(MembershipEventSchemaUnfrozen {
                    reason: UnfreezeReason::Cancelled,
                    start_date: LocalDate(date(2026, 11, 10)),
                    end_date: LocalDate(date(2026, 11, 20)),
                    membership_end_date: LocalDate(date(2026, 11, 30)),
                }),
                MembershipEventSchema::Frozen(MembershipEventSchemaFrozen {
                    start_date: LocalDate(date(2026, 11, 10)),
                    end_date: LocalDate(date(2026, 11, 20)),
                    reason: "отпуск".into(),
                    membership_end_date: LocalDate(date(2026, 12, 11)),
                }),
            ]
        );
        assert_eq!(history.entries[0].actor_id, Some(f.ctx.employee.id));
        assert_eq!(
            history.entries[0].actor_name.as_ref(),
            Some(&f.ctx.employee.name)
        );

        let unpaid = state
            .unpaid_sessions(
                &mut call(),
                f.ctx.clone(),
                UnpaidSessionsRequest { membership_id: id },
            )
            .await
            .unwrap();
        assert_eq!(
            unpaid
                .sessions
                .iter()
                .map(|it| it.session_id)
                .collect::<Vec<_>>(),
            [session]
        );
    }

    #[tokio::test]
    async fn other_org_membership_is_not_found_and_not_listed() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let state = state_at(&f, date(2026, 10, 16));
        let request = issue_request(client, f.group_id, None);
        let id = request.id;
        state
            .issue(&mut call(), f.ctx.clone(), request)
            .await
            .unwrap();
        let (other, _) = f.other_org().await.unwrap();

        let list = state
            .list(
                &mut call(),
                other.clone(),
                MembershipListRequest { client_id: client },
            )
            .await
            .unwrap();
        assert!(list.memberships.is_empty());
        let errors = [
            state
                .history(
                    &mut call(),
                    other.clone(),
                    MembershipHistoryRequest { membership_id: id },
                )
                .await
                .map(|_| ()),
            state
                .unpaid_sessions(
                    &mut call(),
                    other.clone(),
                    UnpaidSessionsRequest { membership_id: id },
                )
                .await
                .map(|_| ()),
            state
                .close(
                    &mut call(),
                    other.clone(),
                    CloseMembershipRequest { membership_id: id },
                )
                .await,
            state
                .revoke(
                    &mut call(),
                    other.clone(),
                    RevokeMembershipRequest { membership_id: id },
                )
                .await,
            state
                .repay_debt(
                    &mut call(),
                    other.clone(),
                    RepayDebtRequest {
                        membership_id: id,
                        session_ids: vec![SessionId::generate()],
                    },
                )
                .await,
        ];
        for error in errors {
            assert_eq!(error.unwrap_err().code(), "MEMBERSHIP_NOT_FOUND");
        }
        assert!(matches!(
            f.reload(id).await.unwrap(),
            memberships::Membership::Active(_)
        ));
    }

    #[tokio::test]
    async fn issue_into_other_org_group_is_rejected() {
        let f = MembershipFixture::new().await.unwrap();
        let (other, foreign_group) = f.other_org().await.unwrap();
        let state = state_at(&f, date(2026, 10, 16));
        let client = f.client().await.unwrap();
        let foreign_client = f.client_of(&other).await.unwrap();

        let error = state
            .issue(
                &mut call(),
                f.ctx.clone(),
                issue_request(client, foreign_group, None),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "GROUP_NOT_FOUND");
        let error = state
            .issue(
                &mut call(),
                f.ctx.clone(),
                issue_request(foreign_client, f.group_id, None),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SALE_CLIENT_NOT_ACTIVE");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM memberships")
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }
}
