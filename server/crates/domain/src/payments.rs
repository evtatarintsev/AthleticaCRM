//! Платежи через платёжный шлюз — пополнение баланса организации: аналог `domain/payment` (`Payment`,
//! `DbPayments`, `PaymentGateway`) и подтверждения `usecases/payments/ConfirmPayment.kt`.
//!
//! Шлюз — трейт [`PaymentGateway`] (реализация ЮKassa — `server::yookassa`); сетевой вызов идёт вне
//! транзакции базы, поэтому инициацию платежа собирает реализация `PaymentsApi`, а здесь — проверки, запись
//! платежа и подтверждение оплаты с зачислением.

use std::future::Future;
use std::pin::Pin;

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, OrgId, RawUuid};
use athletica_core::money::{Currency, Money};
use athletica_core::permissions::UserPermission;
use i18n::finance::ORG_BALANCE_ACCESS_DENIED;
use i18n::payments::PAYMENT_AMOUNT_NOT_POSITIVE;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};

/// Имя шлюза ЮKassa в `payment_transactions.gateway_name`.
pub const YOOKASSA: &str = "yookassa";

/// Код ошибки: платёж не найден или уже не ожидает оплаты — допустимое повторное уведомление.
pub const PAYMENT_ALREADY_PROCESSED: &str = "PAYMENT_ALREADY_PROCESSED";

/// Код ошибки: шлюз не подтвердил оплату — не знает платёж, не оплачен или сумма расходится.
pub const PAYMENT_NOT_CONFIRMED: &str = "PAYMENT_NOT_CONFIRMED";

/// Результат обращения к шлюзу: трейт используется как `dyn`, поэтому future — в коробке.
pub type GatewayFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Платёжный шлюз (`PaymentGateway`). Сбой шлюза — сеть, отказ API, негодный ответ — ошибка сервера
/// ([`AppError::Internal`], HTTP 500), как `PaymentGatewayError`.
pub trait PaymentGateway: Send + Sync {
    /// Создаёт платёж на стороне шлюза и возвращает ссылку на форму оплаты.
    fn create_payment<'a>(
        &'a self,
        request: &'a PaymentCreateRequest,
    ) -> GatewayFuture<'a, PaymentCreateResult>;

    /// Платёж [external_payment_id] по данным самого шлюза; `None` — шлюз такого платежа не знает.
    fn payment<'a>(
        &'a self,
        external_payment_id: &'a str,
    ) -> GatewayFuture<'a, Option<GatewayPayment>>;
}

/// Запрос на создание платежа у шлюза.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentCreateRequest {
    /// UUID v7 нашей стороны: шлюз по нему отбрасывает повторы запроса.
    pub idempotency_key: String,
    /// Сумма платежа.
    pub amount: Money,
    /// Назначение платежа на форме оплаты.
    pub description: String,
    /// Организация, инициировавшая платёж.
    pub org_id: OrgId,
}

/// Платёж, созданный шлюзом.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentCreateResult {
    /// Идентификатор платежа у шлюза — `payment_transactions.external_payment_id`.
    pub external_payment_id: String,
    /// Адрес формы оплаты для перехода пользователя.
    pub confirmation_url: String,
}

/// Платёж по данным шлюза.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GatewayPayment {
    /// Шлюз подтверждает оплату.
    pub succeeded: bool,
    /// Сумма и валюта у шлюза.
    pub amount: Money,
}

/// Статус платёжной транзакции (`payment_status`): ожидает → оплачен | отменён.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentStatus {
    /// Ожидает оплаты пользователем.
    Pending,
    /// Оплачен, сумма зачислена на баланс организации.
    Paid,
    /// Отменён.
    Cancelled,
}

impl PaymentStatus {
    /// Статус по значению enum БД.
    fn from_db(code: &str) -> Result<Self, AppError> {
        match code {
            "pending" => Ok(Self::Pending),
            "paid" => Ok(Self::Paid),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(AppError::Internal(anyhow::anyhow!(
                "Неизвестный статус платежа {other}"
            ))),
        }
    }
}

/// Платёжная транзакция (`Payment`) — поля, которые нужны командам.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    /// Внутренний идентификатор (UUID v7).
    pub id: RawUuid,
    /// Организация, инициировавшая платёж.
    pub org_id: OrgId,
    /// Идентификатор платежа у шлюза.
    pub external_payment_id: String,
    /// Сумма платежа.
    pub amount: Money,
    /// Статус.
    pub status: PaymentStatus,
    /// Сотрудник, инициировавший платёж.
    pub created_by: EmployeeId,
    /// Момент подтверждения оплаты; `None`, пока не оплачен.
    pub confirmed_at: Option<Timestamp>,
}

/// Строка `payment_transactions` в порядке [`RETURNING`].
type PaymentRow = (
    RawUuid,
    OrgId,
    String,
    Decimal,
    String,
    String,
    EmployeeId,
    Option<jiff_sqlx::Timestamp>,
);

/// Колонки строки [`PaymentRow`].
const RETURNING: &str = "RETURNING id, org_id, external_payment_id, amount, currency, status::text, created_by, confirmed_at";

impl Payment {
    /// Платёж из строки [row].
    fn from_row(row: PaymentRow) -> Result<Self, AppError> {
        let (id, org_id, external_payment_id, amount, currency, status, created_by, confirmed_at) =
            row;
        Ok(Self {
            id,
            org_id,
            external_payment_id,
            amount: Money::from_db(amount, Currency::from_code(&currency)?)?,
            status: PaymentStatus::from_db(&status)?,
            created_by,
            confirmed_at: confirmed_at.map(|it| it.to_jiff()),
        })
    }
}

/// Проверки инициации платежа на [amount] сотрудником [ctx] до обращения к шлюзу (`initiatePayment`): право
/// `CAN_MANAGE_ORG_BALANCE` (`requireOrgBalanceAccess`), затем положительная сумма.
pub fn ensure_can_initiate(ctx: &EmployeeCtx, amount: Money) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageOrgBalance),
        "PERMISSION_DENIED",
        ORG_BALANCE_ACCESS_DENIED.get(ctx.lang)
    );
    ensure_amount_positive(amount)
}

/// Сумма платежа [amount] положительна, иначе `PAYMENT_AMOUNT_NOT_POSITIVE` (`ensurePaymentAmountPositive`).
fn ensure_amount_positive(amount: Money) -> Result<(), AppError> {
    athletica_core::ensure!(
        amount.is_positive(),
        "PAYMENT_AMOUNT_NOT_POSITIVE",
        PAYMENT_AMOUNT_NOT_POSITIVE.get(athletica_core::lang::Lang::Ru)
    );
    Ok(())
}

/// Записывает ожидающий платёж шлюза [gateway_name] с идентификатором [external_payment_id] на [amount] с
/// назначением [description] и адресом формы оплаты [confirmation_url]; автор — сотрудник [ctx]. Пишет в
/// журнал аудита создание `payment_transaction` со снимком суммы, валюты и идентификатора у шлюза.
pub async fn create(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    gateway_name: &str,
    external_payment_id: &str,
    amount: Money,
    description: &str,
    confirmation_url: &str,
) -> Result<Payment, AppError> {
    ensure_amount_positive(amount)?;
    let row: PaymentRow = sqlx::query_as(&format!(
        "INSERT INTO payment_transactions
             (id, org_id, gateway_name, external_payment_id, amount, currency,
              status, description, created_by, confirmation_url)
         VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7, $8, $9)
         {RETURNING}"
    ))
    .bind(RawUuid::generate())
    .bind(ctx.org_id)
    .bind(gateway_name)
    .bind(external_payment_id)
    .bind(amount.to_db())
    .bind(amount.currency.code())
    .bind(description)
    .bind(ctx.employee.id)
    .bind(confirmation_url)
    .fetch_one(&mut *tx)
    .await?;
    let payment = Payment::from_row(row)?;
    audit::log(
        ctx,
        tx,
        AuditAction::Create,
        "payment_transaction",
        payment.id,
        Some(json!({
            "amount": amount.minor_units,
            "currency": amount.currency.code(),
            "externalId": external_payment_id,
        })),
    )
    .await?;
    Ok(payment)
}

/// Отмечает оплаченным в момент [now] ожидающий платёж [external_payment_id] шлюза [gateway_name]
/// (`markAsPaid`); поиск по глобально уникальной паре, без организации. Не найден или уже не ожидает —
/// [`PAYMENT_ALREADY_PROCESSED`]. Параллельное уведомление ждёт блокировку строки и после фиксации первого
/// не находит ожидающего платежа.
async fn mark_as_paid(
    tx: &mut PgConnection,
    now: Timestamp,
    gateway_name: &str,
    external_payment_id: &str,
) -> Result<Payment, AppError> {
    let row: Option<PaymentRow> = sqlx::query_as(&format!(
        "UPDATE payment_transactions
         SET    status = 'paid', confirmed_at = $3
         WHERE  gateway_name = $1 AND external_payment_id = $2 AND status = 'pending'
         {RETURNING}"
    ))
    .bind(gateway_name)
    .bind(external_payment_id)
    .bind(now.to_sqlx())
    .fetch_optional(tx)
    .await?;
    let row = athletica_core::ensure_some!(
        row,
        PAYMENT_ALREADY_PROCESSED,
        format!("Транзакция не найдена или уже обработана: {external_payment_id}")
    );
    Payment::from_row(row)
}

/// Подтверждает оплату платежа [external_payment_id] шлюза [gateway_name] в момент [now] и зачисляет его
/// сумму на баланс организации платежа (`confirmPayment`), если шлюз сам подтверждает оплату: [gateway_payment]
/// — платёж по данным шлюза, оплаченный, с той же суммой и валютой. Иначе — [`PAYMENT_NOT_CONFIRMED`].
/// Неизвестный или уже оплаченный платёж — [`PAYMENT_ALREADY_PROCESSED`]. Отметка и зачисление идут в
/// транзакции [tx]: любая ошибка после отметки откатывает обе записи, если вызывающий не фиксирует [tx].
pub async fn confirm(
    tx: &mut PgConnection,
    now: Timestamp,
    gateway_name: &str,
    external_payment_id: &str,
    gateway_payment: Option<GatewayPayment>,
) -> Result<(), AppError> {
    let not_confirmed = |reason: String| {
        AppError::domain(
            PAYMENT_NOT_CONFIRMED,
            format!("Шлюз не подтвердил оплату {external_payment_id}: {reason}"),
        )
    };
    let gateway_payment = athletica_core::ensure_some!(
        gateway_payment,
        not_confirmed("платёж неизвестен шлюзу".into())
    );
    athletica_core::ensure!(
        gateway_payment.succeeded,
        not_confirmed("платёж не оплачен".into())
    );
    let payment = mark_as_paid(&mut *tx, now, gateway_name, external_payment_id).await?;
    athletica_core::ensure!(
        payment.amount == gateway_payment.amount,
        not_confirmed(format!(
            "у шлюза сумма {}, ожидалась {}",
            gateway_payment.amount, payment.amount
        ))
    );
    let system = crate::org::system_ctx(&mut *tx, payment.org_id).await?;
    crate::org_balance::replenish(
        &system,
        tx,
        payment.amount,
        &format!(
            "Пополнение баланса, платёж #{}",
            payment.external_payment_id
        ),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    fn paid(amount: Money) -> Option<GatewayPayment> {
        Some(GatewayPayment {
            succeeded: true,
            amount,
        })
    }

    /// Организация с сотрудником в базе и контекстом с правом на баланс.
    async fn owner(db: &TestDb) -> EmployeeCtx {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    async fn insert_pending(
        db: &TestDb,
        ctx: &EmployeeCtx,
        external: &str,
        amount: Money,
    ) -> Payment {
        let mut tx = db.pool.begin().await.unwrap();
        let payment = create(
            ctx,
            &mut tx,
            YOOKASSA,
            external,
            amount,
            "Пополнение",
            &format!("https://yookassa.ru/pay/{external}"),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        payment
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

    /// Записи журнала баланса организации [org]: сумма и описание.
    async fn journal(db: &TestDb, org: OrgId) -> Vec<(Decimal, String)> {
        sqlx::query_as(
            "SELECT amount, description FROM org_balance_journal WHERE org_id = $1 ORDER BY created_at",
        )
        .bind(org)
        .fetch_all(&db.pool)
        .await
        .unwrap()
    }

    /// Подтверждение в своей транзакции, как вебхук: фиксация только при успехе.
    async fn confirm_tx(
        db: &TestDb,
        external: &str,
        gateway: Option<GatewayPayment>,
    ) -> Result<(), AppError> {
        let mut tx = db.pool.begin().await.unwrap();
        confirm(&mut tx, Timestamp::UNIX_EPOCH, YOOKASSA, external, gateway).await?;
        tx.commit().await.unwrap();
        Ok(())
    }

    /// `DbPaymentsTest.create`: ожидающий платёж с автором и снимком аудита.
    #[tokio::test]
    async fn create_stores_pending_payment_and_audits_it() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let payment = insert_pending(&db, &ctx, "ext_001", rub(10_000)).await;
        assert_eq!(payment.status, PaymentStatus::Pending);
        assert_eq!(payment.confirmed_at, None);
        assert_eq!(payment.external_payment_id, "ext_001");
        assert_eq!(payment.amount, rub(10_000));
        assert_eq!(payment.created_by, ctx.employee.id);
        assert_eq!(payment.org_id, ctx.org_id);
        let (action, entity, data): (String, RawUuid, serde_json::Value) = sqlx::query_as(
            "SELECT action_type, entity_id, data FROM audit_logs WHERE entity_type = 'payment_transaction'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(action, "create");
        assert_eq!(entity, payment.id);
        assert_eq!(
            data,
            json!({"amount": 10_000, "currency": "RUB", "externalId": "ext_001"})
        );
    }

    #[tokio::test]
    async fn create_rejects_not_positive_amount() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let mut tx = db.pool.begin().await.unwrap();
        let error = create(&ctx, &mut tx, YOOKASSA, "ext", rub(0), "x", "u")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PAYMENT_AMOUNT_NOT_POSITIVE");
    }

    #[test]
    fn initiate_needs_org_balance_permission_before_amount() {
        let ctx = athletica_core::testing::employee_ctx(OrgId::generate());
        let error = ensure_can_initiate(&ctx, rub(0)).unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        let mut owner = ctx;
        owner.employee.is_owner = true;
        assert!(ensure_can_initiate(&owner, rub(1)).is_ok());
        for amount in [0, -10_000] {
            let error = ensure_can_initiate(&owner, rub(amount)).unwrap_err();
            assert_eq!(error.code(), "PAYMENT_AMOUNT_NOT_POSITIVE");
        }
    }

    /// `ConfirmPaymentTest`: успешная оплата отмечает платёж в момент часов и зачисляет сумму один раз;
    /// повтор — `PAYMENT_ALREADY_PROCESSED` без второго зачисления.
    #[tokio::test]
    async fn confirm_marks_paid_and_credits_once() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        insert_pending(&db, &ctx, "ext_ok", rub(100_000)).await;

        confirm_tx(&db, "ext_ok", paid(rub(100_000))).await.unwrap();
        let again = confirm_tx(&db, "ext_ok", paid(rub(100_000)))
            .await
            .unwrap_err();

        assert_eq!(again.code(), PAYMENT_ALREADY_PROCESSED);
        assert_eq!(status(&db, "ext_ok").await, "paid");
        let confirmed: jiff_sqlx::Timestamp = sqlx::query_scalar(
            "SELECT confirmed_at FROM payment_transactions WHERE external_payment_id = 'ext_ok'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(confirmed.to_jiff(), Timestamp::UNIX_EPOCH);
        assert_eq!(
            journal(&db, ctx.org_id).await,
            [(
                Decimal::new(100_000, 2),
                "Пополнение баланса, платёж #ext_ok".to_owned()
            )]
        );
    }

    #[tokio::test]
    async fn confirm_of_unknown_payment_changes_nothing() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let error = confirm_tx(&db, "ext_unknown", paid(rub(100)))
            .await
            .unwrap_err();
        assert_eq!(error.code(), PAYMENT_ALREADY_PROCESSED);
        assert!(journal(&db, ctx.org_id).await.is_empty());
    }

    /// Поддельное уведомление: шлюз не знает платёж, не оплатил его или знает другую сумму — платёж ждёт,
    /// баланс не меняется.
    #[tokio::test]
    async fn confirm_without_gateway_confirmation_keeps_payment_pending() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        insert_pending(&db, &ctx, "ext_forged", rub(100_000)).await;
        let cases = [
            None,
            Some(GatewayPayment {
                succeeded: false,
                amount: rub(100_000),
            }),
            paid(rub(100)),
            paid(Money::new(100_000, Currency::Usd)),
        ];
        for gateway in cases {
            let error = confirm_tx(&db, "ext_forged", gateway).await.unwrap_err();
            assert_eq!(error.code(), PAYMENT_NOT_CONFIRMED, "{gateway:?}");
        }
        assert_eq!(status(&db, "ext_forged").await, "pending");
        assert!(journal(&db, ctx.org_id).await.is_empty());
    }

    /// Отказ зачисления (валюта платежа не валюта организации) откатывает отметку оплаты.
    #[tokio::test]
    async fn failed_credit_rolls_back_payment_mark() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        let usd = Money::new(100_000, Currency::Usd);
        insert_pending(&db, &ctx, "ext_usd", usd).await;
        let error = confirm_tx(&db, "ext_usd", paid(usd)).await.unwrap_err();
        assert_eq!(error.code(), "BALANCE_CURRENCY_MISMATCH");
        assert_eq!(status(&db, "ext_usd").await, "pending");
        assert!(journal(&db, ctx.org_id).await.is_empty());
    }

    /// Платёж зачисляется на баланс своей организации, а не другой с тем же сервером.
    #[tokio::test]
    async fn confirm_credits_payment_organization_only() {
        let db = TestDb::new().await.unwrap();
        let ours = owner(&db).await;
        let other = owner(&db).await;
        insert_pending(&db, &ours, "ext_ours", rub(5_000)).await;
        confirm_tx(&db, "ext_ours", paid(rub(5_000))).await.unwrap();
        assert_eq!(journal(&db, ours.org_id).await.len(), 1);
        assert!(journal(&db, other.org_id).await.is_empty());
    }

    /// Два параллельных уведомления об одном платеже: второе ждёт блокировку строки, после фиксации первого не
    /// находит ожидающего платежа — сумма зачислена ровно один раз.
    #[tokio::test]
    async fn concurrent_confirmations_credit_once() {
        let db = TestDb::new().await.unwrap();
        let ctx = owner(&db).await;
        insert_pending(&db, &ctx, "ext_race", rub(7_500)).await;

        let mut first = db.pool.begin().await.unwrap();
        confirm(
            &mut first,
            Timestamp::UNIX_EPOCH,
            YOOKASSA,
            "ext_race",
            paid(rub(7_500)),
        )
        .await
        .unwrap();
        let second = tokio::spawn({
            let pool = db.pool.clone();
            async move {
                let mut tx = pool.begin().await.unwrap();
                confirm(
                    &mut tx,
                    Timestamp::UNIX_EPOCH,
                    YOOKASSA,
                    "ext_race",
                    paid(rub(7_500)),
                )
                .await
                .map(|()| tx)
            }
        });
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(!second.is_finished(), "второе уведомление ждёт блокировку");
        first.commit().await.unwrap();

        let error = second.await.unwrap().unwrap_err();
        assert_eq!(error.code(), PAYMENT_ALREADY_PROCESSED);
        assert_eq!(journal(&db, ctx.org_id).await.len(), 1);
    }
}
