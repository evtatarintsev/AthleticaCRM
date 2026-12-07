//! Раздел 5 «Финансы», платежи — реализация `PaymentsApi` (аналог `routes/PaymentRoutes.kt` и
//! `usecases/payments/InitiatePayment.kt`) и вебхук ЮKassa `POST /api/checkout/yookassa` вне спеки (аналог
//! `routes/CheckoutRoutes.kt`).
//!
//! ЮKassa уведомления не подписывает, поэтому телу уведомления сервер не доверяет: платёж из него
//! запрашивается у шлюза, и зачисляется только оплата, которую подтвердил сам шлюз (`domain::payments::confirm`).

use std::sync::Arc;

use api::generated::models::{InitiatePaymentRequest, PaymentUrlResponse};
use api::generated::payments::{PaymentsApi, payments_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::money::Money;
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use domain::payments::{
    self, PAYMENT_ALREADY_PROCESSED, PAYMENT_NOT_CONFIRMED, PaymentCreateRequest, YOOKASSA,
};
use serde::Deserialize;

use crate::state::AppState;

/// Маршруты платежей и вебхука ЮKassa над состоянием [state]; вебхук — без аутентификации, его вызывает шлюз.
pub fn routes(state: &Arc<AppState>) -> Router {
    payments_routes(state.clone(), state.clone()).merge(
        Router::new()
            .route("/api/checkout/yookassa", post(yookassa_webhook))
            .with_state(state.clone()),
    )
}

impl PaymentsApi for AppState {
    /// Инициирует пополнение баланса организации на `amount` минорных единиц её валюты: проверки — до
    /// обращения к шлюзу, платёж у шлюза — вне транзакции базы, затем ожидающая транзакция с аудитом.
    async fn initiate(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: InitiatePaymentRequest,
    ) -> Result<PaymentUrlResponse, AppError> {
        let amount = Money::new(body.amount, ctx.currency);
        payments::ensure_can_initiate(&ctx, amount)?;
        let created = self
            .payment_gateway
            .create_payment(&PaymentCreateRequest {
                idempotency_key: uuid::Uuid::now_v7().to_string(),
                amount,
                description: body.description.clone(),
                org_id: ctx.org_id,
            })
            .await?;
        let mut tx = self.db.begin().await?;
        let payment = payments::create(
            &ctx,
            &mut tx,
            YOOKASSA,
            &created.external_payment_id,
            amount,
            &body.description,
            &created.confirmation_url,
        )
        .await?;
        tx.commit().await?;
        Ok(PaymentUrlResponse {
            payment_id: payment.id,
            confirmation_url: created.confirmation_url,
        })
    }
}

/// Уведомление ЮKassa (`YookassaWebhook`): все поля обязательны, как у kotlinx; неизвестные пропускаются.
#[derive(Deserialize)]
struct YookassaWebhook {
    /// Тип уведомления (`notification`).
    #[serde(rename = "type")]
    #[expect(
        dead_code,
        reason = "поле только проверяется при разборе, как в Kotlin"
    )]
    kind: String,
    /// Событие: `payment.succeeded` и др.
    event: String,
    /// Платёж уведомления.
    object: YookassaWebhookPayment,
}

/// Платёж в теле уведомления; кроме идентификатора, ему не доверяем.
#[derive(Deserialize)]
#[expect(
    dead_code,
    reason = "статус и сумма только проверяются при разборе, как в Kotlin"
)]
struct YookassaWebhookPayment {
    /// Идентификатор платежа у ЮKassa.
    id: String,
    /// Статус по уведомлению.
    status: String,
    /// Сумма по уведомлению.
    amount: YookassaWebhookAmount,
}

/// Сумма в уведомлении.
#[derive(Deserialize)]
#[expect(
    dead_code,
    reason = "поля только проверяются при разборе, как в Kotlin"
)]
struct YookassaWebhookAmount {
    /// Сумма в основных единицах.
    value: String,
    /// Код валюты.
    currency: String,
}

/// `POST /api/checkout/yookassa`: неразборчивое тело — 400 без обращения к шлюзу; событие, кроме
/// `payment.succeeded`, — 200 без действий; иначе платёж запрашивается у шлюза и подтверждается. Повтор
/// уведомления, неизвестный или не подтверждённый шлюзом платёж — 200 (запись в лог); сбой шлюза или
/// зачисления — 500 (`INTERNAL_ERROR`), чтобы ЮKassa повторила доставку. Тело ответов 200 и 400 пустое.
async fn yookassa_webhook(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Result<StatusCode, AppError> {
    // тело читается через Value, как у kotlinx: у повторённого ключа — последнее значение
    let webhook = match serde_json::from_slice(&body).and_then(serde_json::from_value) {
        Ok(webhook) => webhook,
        Err(err) => {
            tracing::warn!("Не удалось распарсить webhook ЮKassa: {err}");
            return Ok(StatusCode::BAD_REQUEST);
        }
    };
    let YookassaWebhook { event, object, .. } = webhook;
    if event != "payment.succeeded" {
        return Ok(StatusCode::OK);
    }
    let external_id = object.id;
    let gateway_payment = state.payment_gateway.payment(&external_id).await?;
    let mut tx = state.db.begin().await?;
    match payments::confirm(
        &mut tx,
        state.clock.now(),
        YOOKASSA,
        &external_id,
        gateway_payment,
    )
    .await
    {
        Ok(()) => tx.commit().await?,
        Err(AppError::Domain { code, message }) if code == PAYMENT_ALREADY_PROCESSED => {
            tracing::warn!("Webhook обработан ранее или платёж не найден: {message}");
        }
        Err(AppError::Domain { code, message }) if code == PAYMENT_NOT_CONFIRMED => {
            tracing::warn!("Уведомление ЮKassa не подтверждено шлюзом: {message}");
        }
        Err(AppError::Domain { code, .. }) => {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Зачисление платежа {external_id} не удалось: {code}"
            )));
        }
        Err(err) => return Err(err),
    }
    Ok(StatusCode::OK)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use athletica_core::money::Currency;
    use athletica_core::permissions::UserPermission;
    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use domain::payments::{GatewayFuture, GatewayPayment, PaymentCreateResult, PaymentGateway};
    use rust_decimal::Decimal;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Шлюз-заглушка: оплаченные платежи — [paid], [fail] — сбой на любой запрос; запросы — в [calls].
    #[derive(Default)]
    struct FakeGateway {
        /// Платежи, которые шлюз знает, по идентификатору.
        paid: Mutex<HashMap<String, GatewayPayment>>,
        /// Отвечать сбоем шлюза.
        fail: bool,
        /// `create` на создание платежа, идентификатор — на запрос платежа.
        calls: Mutex<Vec<String>>,
    }

    impl FakeGateway {
        fn failing() -> Self {
            Self {
                fail: true,
                ..Self::default()
            }
        }

        /// Шлюз знает платёж [id] оплаченным на [amount].
        fn pay(&self, id: &str, amount: Money) {
            self.paid.lock().unwrap().insert(
                id.into(),
                GatewayPayment {
                    succeeded: true,
                    amount,
                },
            );
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }

        fn answer<T: Send + 'static>(&self, call: String, value: T) -> GatewayFuture<'_, T> {
            self.calls.lock().unwrap().push(call);
            let fail = self.fail;
            Box::pin(async move {
                if fail {
                    return Err(AppError::Internal(anyhow::anyhow!("ЮKassa недоступна")));
                }
                Ok(value)
            })
        }
    }

    impl PaymentGateway for FakeGateway {
        fn create_payment<'a>(
            &'a self,
            _: &'a PaymentCreateRequest,
        ) -> GatewayFuture<'a, PaymentCreateResult> {
            let n = self.calls().len() + 1;
            self.answer(
                "create".into(),
                PaymentCreateResult {
                    external_payment_id: format!("ext_{n}"),
                    confirmation_url: format!("https://yookassa.ru/pay/ext_{n}"),
                },
            )
        }

        fn payment<'a>(&'a self, id: &'a str) -> GatewayFuture<'a, Option<GatewayPayment>> {
            let payment = self.paid.lock().unwrap().get(id).copied();
            self.answer(id.into(), payment)
        }
    }

    fn state_with(pool: sqlx::PgPool, gateway: Arc<FakeGateway>) -> Arc<AppState> {
        Arc::new(AppState {
            payment_gateway: gateway,
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap()
        })
    }

    fn lazy_pool() -> sqlx::PgPool {
        PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap()
    }

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    async fn post(state: &Arc<AppState>, path: &str, body: &str) -> StatusCode {
        let request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .body(Body::from(body.to_owned()))
            .unwrap();
        crate::app(state.clone())
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    /// Неподписанное уведомление об успешной оплате платежа [id].
    fn notification(id: &str) -> String {
        serde_json::json!({
            "type": "notification",
            "event": "payment.succeeded",
            "object": {"id": id, "status": "succeeded", "amount": {"value": "100.00", "currency": "RUB"}},
        })
        .to_string()
    }

    async fn webhook(state: &Arc<AppState>, id: &str) -> StatusCode {
        post(state, "/api/checkout/yookassa", &notification(id)).await
    }

    #[tokio::test]
    async fn initiate_needs_employee_token_and_old_webhook_path_is_not_served() {
        let state = state_with(lazy_pool(), Arc::default());
        assert_eq!(
            post(&state, "/api/payments/initiate", "").await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            post(&state, "/checkout/yookassa", "{}").await,
            StatusCode::NOT_FOUND
        );
    }

    /// Неразборчивое тело — 400 без обращения к шлюзу; событие, кроме оплаты, — 200 без обращения.
    #[tokio::test]
    async fn bad_body_is_400_and_other_events_are_ignored() {
        let gateway = Arc::new(FakeGateway::default());
        let state = state_with(lazy_pool(), gateway.clone());
        for body in [
            "{}",
            "",
            "not json",
            r#"{"type":"notification","event":"payment.succeeded","object":{"id":"p"}}"#,
        ] {
            assert_eq!(
                post(&state, "/api/checkout/yookassa", body).await,
                StatusCode::BAD_REQUEST,
                "{body}"
            );
        }
        let canceled = notification("p").replace("payment.succeeded", "payment.canceled");
        assert_eq!(
            post(&state, "/api/checkout/yookassa", &canceled).await,
            StatusCode::OK
        );
        assert!(gateway.calls().is_empty());
    }

    #[tokio::test]
    async fn gateway_failure_is_500_for_redelivery() {
        let state = state_with(lazy_pool(), Arc::new(FakeGateway::failing()));
        assert_eq!(
            webhook(&state, "p").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    /// Сумма журнала баланса организации [ctx] в минорных единицах и число записей.
    async fn balance(db: &TestDb, ctx: &EmployeeCtx) -> (i64, i64) {
        let (sum, count): (Decimal, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(amount), 0), COUNT(*) FROM org_balance_journal WHERE org_id = $1",
        )
        .bind(ctx.org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        (
            Money::from_db(sum, Currency::Rub).unwrap().minor_units,
            count,
        )
    }

    async fn status(db: &TestDb, external: &str) -> String {
        sqlx::query_scalar(
            "SELECT status::text FROM payment_transactions WHERE external_payment_id = $1",
        )
        .bind(external)
        .fetch_one(&db.pool)
        .await
        .unwrap()
    }

    /// Владелец новой организации (право на баланс есть) со строкой сотрудника в базе.
    async fn owner(db: &TestDb) -> EmployeeCtx {
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.is_owner = true;
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    async fn initiate(
        state: &AppState,
        ctx: &EmployeeCtx,
        amount: i64,
    ) -> Result<PaymentUrlResponse, AppError> {
        PaymentsApi::initiate(
            state,
            &mut Call::new(Request::new(Body::empty())).0,
            ctx.clone(),
            InitiatePaymentRequest {
                amount,
                description: "Пополнение баланса".into(),
            },
        )
        .await
    }

    async fn payment_count(db: &TestDb) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM payment_transactions")
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    /// `InitiatePaymentTest` и e2e M18: без права и с непозитивной суммой — отказ без обращения к шлюзу;
    /// сбой шлюза — ошибка без записи; иначе ожидающий платёж и адрес формы оплаты.
    #[tokio::test]
    async fn initiate_checks_before_gateway_and_records_pending_payment() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let mut cashier = owner.clone();
        cashier.employee.is_owner = false;
        cashier.employee.permissions.granted = [UserPermission::CanAcceptPayments].into();

        let gateway = Arc::new(FakeGateway::default());
        let state = state_with(db.pool.clone(), gateway.clone());
        let error = initiate(&state, &cashier, 10_000).await.unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        for amount in [0, -10_000] {
            let error = initiate(&state, &owner, amount).await.unwrap_err();
            assert_eq!(error.code(), "PAYMENT_AMOUNT_NOT_POSITIVE");
        }
        assert!(gateway.calls().is_empty());

        let failing = state_with(db.pool.clone(), Arc::new(FakeGateway::failing()));
        let error = initiate(&failing, &owner, 150_000).await.unwrap_err();
        assert_eq!(error.code(), "INTERNAL_ERROR");
        assert_eq!(payment_count(&db).await, 0);

        let response = initiate(&state, &owner, 150_000).await.unwrap();
        assert_eq!(response.confirmation_url, "https://yookassa.ru/pay/ext_1");
        assert_eq!(gateway.calls(), ["create"]);
        assert_eq!(status(&db, "ext_1").await, "pending");
        let (id, org, amount): (athletica_core::ids::RawUuid, athletica_core::ids::OrgId, Decimal) = sqlx::query_as(
            "SELECT id, org_id, amount FROM payment_transactions WHERE external_payment_id = 'ext_1'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(id, response.payment_id);
        assert_eq!(org, owner.org_id);
        assert_eq!(amount, Decimal::new(150_000, 2));
        assert_eq!(balance(&db, &owner).await, (0, 0));
    }

    /// `CheckoutRouteTest` и e2e M17/M19: поддельное уведомление (шлюз платёж оплаченным не знает) — 200 без
    /// зачисления; подтверждённое шлюзом — 200 и зачисление; повтор и неизвестный платёж — 200 без второго.
    #[tokio::test]
    async fn webhook_credits_confirmed_payment_exactly_once() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let gateway = Arc::new(FakeGateway::default());
        let state = state_with(db.pool.clone(), gateway.clone());
        initiate(&state, &owner, 150_000).await.unwrap();

        assert_eq!(webhook(&state, "ext_1").await, StatusCode::OK);
        assert_eq!(balance(&db, &owner).await, (0, 0));
        assert_eq!(status(&db, "ext_1").await, "pending");

        gateway.pay("ext_1", rub(150_000));
        assert_eq!(webhook(&state, "ext_1").await, StatusCode::OK);
        assert_eq!(balance(&db, &owner).await, (150_000, 1));
        assert_eq!(webhook(&state, "ext_1").await, StatusCode::OK);
        assert_eq!(webhook(&state, "неизвестный-платёж").await, StatusCode::OK);
        assert_eq!(balance(&db, &owner).await, (150_000, 1));
        assert_eq!(status(&db, "ext_1").await, "paid");
        assert_eq!(
            gateway.calls(),
            ["create", "ext_1", "ext_1", "ext_1", "неизвестный-платёж"]
        );
    }

    /// Другая сумма у шлюза — 200 без зачисления, платёж ждёт.
    #[tokio::test]
    async fn webhook_with_other_gateway_amount_does_not_credit() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let gateway = Arc::new(FakeGateway::default());
        let state = state_with(db.pool.clone(), gateway.clone());
        initiate(&state, &owner, 150_000).await.unwrap();
        gateway.pay("ext_1", rub(100));
        assert_eq!(webhook(&state, "ext_1").await, StatusCode::OK);
        assert_eq!(balance(&db, &owner).await, (0, 0));
        assert_eq!(status(&db, "ext_1").await, "pending");
    }

    /// Сбой зачисления (валюта платежа не валюта организации) — 500 для повтора доставки, отметка откатывается.
    #[tokio::test]
    async fn webhook_credit_failure_is_500_and_keeps_payment_pending() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let usd = Money::new(10_000, Currency::Usd);
        let mut tx = db.pool.begin().await.unwrap();
        payments::create(&owner, &mut tx, YOOKASSA, "ext_usd", usd, "d", "u")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let gateway = Arc::new(FakeGateway::default());
        gateway.pay("ext_usd", usd);
        let state = state_with(db.pool.clone(), gateway);
        assert_eq!(
            webhook(&state, "ext_usd").await,
            StatusCode::INTERNAL_SERVER_ERROR
        );
        assert_eq!(status(&db, "ext_usd").await, "pending");
        assert_eq!(balance(&db, &owner).await, (0, 0));
    }

    /// Два параллельных уведомления об одном оплаченном платеже — оба 200, сумма зачислена один раз.
    #[tokio::test]
    async fn parallel_webhooks_credit_once() {
        let db = TestDb::new().await.unwrap();
        let owner = owner(&db).await;
        let gateway = Arc::new(FakeGateway::default());
        let state = state_with(db.pool.clone(), gateway.clone());
        initiate(&state, &owner, 150_000).await.unwrap();
        gateway.pay("ext_1", rub(150_000));
        let (first, second) = tokio::join!(webhook(&state, "ext_1"), webhook(&state, "ext_1"));
        assert_eq!((first, second), (StatusCode::OK, StatusCode::OK));
        assert_eq!(balance(&db, &owner).await, (150_000, 1));
    }
}
