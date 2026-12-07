//! Тарифные планы абонементов организации — аналог `domain/tariffs` (`TariffPlan(s)`, `DbTariffPlan(s)`,
//! `AuditTariffPlans`).
//!
//! Тарифы мутабельны: правка влияет только на будущие выдачи, потому что абонемент хранит собственный снимок
//! параметров. Удаления нет — только архив: на тариф ссылаются выданные абонементы. Валюта цены — валюта
//! организации, отдельной колонки нет. Прав на тарифы нет — достаточно токена сотрудника.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::DurationUnit;
use athletica_core::errors::AppError;
use athletica_core::ids::TariffPlanId;
use athletica_core::money::Money;
use athletica_core::values::{NonBlankName, PositiveInt};
use i18n::finance::{TARIFF_NOT_FOUND, TARIFF_PRICE_INVALID};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Тип сущности тарифа в журнале аудита.
const AUDIT_ENTITY: &str = "subscription_tariff";

/// Тарифный план абонемента — шаблон параметров для выдачи.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TariffPlan {
    /// Идентификатор плана.
    id: TariffPlanId,
    /// Отображаемое название.
    name: String,
    /// Количество занятий; `None` — безлимит.
    sessions: Option<i32>,
    /// Числовое значение срока действия.
    duration_value: i32,
    /// Единица срока действия.
    duration_unit: DurationUnit,
    /// Стоимость плана.
    price: Money,
    /// Признак архивного плана.
    archived: bool,
}

impl TariffPlan {
    /// Новый, ещё не сохранённый и не архивный тариф [id] с названием [name], числом занятий [sessions]
    /// (`None` — безлимит), сроком [duration_value] [duration_unit] и ценой [price]; запись — [`TariffPlan::save`].
    pub fn new(
        id: TariffPlanId,
        name: NonBlankName,
        sessions: Option<PositiveInt>,
        duration_value: PositiveInt,
        duration_unit: DurationUnit,
        price: Money,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            sessions: sessions.map(PositiveInt::get),
            duration_value: duration_value.get(),
            duration_unit,
            price,
            archived: false,
        }
    }

    /// Идентификатор плана.
    pub fn id(&self) -> TariffPlanId {
        self.id
    }

    /// Отображаемое название.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Количество занятий; `None` — безлимит.
    pub fn sessions(&self) -> Option<i32> {
        self.sessions
    }

    /// Числовое значение срока действия.
    pub fn duration_value(&self) -> i32 {
        self.duration_value
    }

    /// Единица срока действия.
    pub fn duration_unit(&self) -> DurationUnit {
        self.duration_unit
    }

    /// Стоимость плана.
    pub fn price(&self) -> Money {
        self.price
    }

    /// Признак архивного плана.
    pub fn archived(&self) -> bool {
        self.archived
    }

    /// Копия с новыми параметрами (без записи в БД); архивность сохраняется.
    pub fn with_new(
        self,
        name: NonBlankName,
        sessions: Option<PositiveInt>,
        duration_value: PositiveInt,
        duration_unit: DurationUnit,
        price: Money,
    ) -> Self {
        Self {
            archived: self.archived,
            ..Self::new(
                self.id,
                name,
                sessions,
                duration_value,
                duration_unit,
                price,
            )
        }
    }

    /// Сохраняет параметры тарифа в организации [ctx]: INSERT нового или UPDATE существующего; архивность не
    /// затрагивается. Цена — неотрицательная в валюте организации, иначе `TARIFF_PRICE_INVALID`; id тарифа
    /// другой организации — `TARIFF_NOT_FOUND`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        athletica_core::ensure!(
            self.price.currency == ctx.currency && !self.price.is_negative(),
            "TARIFF_PRICE_INVALID",
            TARIFF_PRICE_INVALID.get(ctx.lang)
        );
        let saved = sqlx::query(
            "INSERT INTO subscription_tariffs
                 (id, org_id, name, sessions_count, duration_value, duration_unit, price)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO UPDATE SET
                 name           = EXCLUDED.name,
                 sessions_count = EXCLUDED.sessions_count,
                 duration_value = EXCLUDED.duration_value,
                 duration_unit  = EXCLUDED.duration_unit,
                 price          = EXCLUDED.price
             WHERE subscription_tariffs.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .bind(self.sessions)
        .bind(self.duration_value)
        .bind(self.duration_unit.code())
        .bind(self.price.to_db())
        .execute(&mut *tx)
        .await?;
        athletica_core::ensure!(
            saved.rows_affected() == 1,
            "TARIFF_NOT_FOUND",
            TARIFF_NOT_FOUND.get(ctx.lang)
        );
        let data = json!({
            "name": self.name,
            "sessions": self.sessions,
            "durationValue": self.duration_value,
            "durationUnit": self.duration_unit,
            "price": self.price,
            "archived": self.archived,
        });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            AUDIT_ENTITY,
            self.id,
            Some(data),
        )
        .await
    }

    /// Архивирует тариф: он исчезает из активного списка, но остаётся для выданных абонементов.
    pub async fn archive(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        self.set_archived(ctx, tx, true).await
    }

    /// Восстанавливает тариф из архива.
    pub async fn unarchive(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
    ) -> Result<(), AppError> {
        self.set_archived(ctx, tx, false).await
    }

    /// Ставит признак архива [value] и пишет его в журнал аудита.
    async fn set_archived(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        value: bool,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE subscription_tariffs SET is_archived = $1 WHERE id = $2 AND org_id = $3",
        )
        .bind(value)
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
        let data = json!({ "archived": value });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            AUDIT_ENTITY,
            self.id,
            Some(data),
        )
        .await
    }
}

/// Строка `subscription_tariffs`: id, название, занятия, срок, единица срока, цена, архив.
type TariffRow = (
    TariffPlanId,
    String,
    Option<i32>,
    i32,
    String,
    Decimal,
    bool,
);

/// Тариф [id] организации [ctx]; `TARIFF_NOT_FOUND`, если его нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: TariffPlanId,
) -> Result<TariffPlan, AppError> {
    let tariff = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(
        tariff,
        "TARIFF_NOT_FOUND",
        TARIFF_NOT_FOUND.get(ctx.lang)
    ))
}

/// Тарифы [ids] организации [ctx], повторы не учитываются; `TARIFF_NOT_FOUND`, если хотя бы одного нет.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[TariffPlanId],
) -> Result<Vec<TariffPlan>, AppError> {
    let mut ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows: Vec<TariffRow> = sqlx::query_as(
        "SELECT id, name, sessions_count, duration_value, duration_unit, price, is_archived
             FROM subscription_tariffs WHERE id = ANY($1) AND org_id = $2",
    )
    .bind(&ids)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    athletica_core::ensure!(
        rows.len() == ids.len(),
        "TARIFF_NOT_FOUND",
        TARIFF_NOT_FOUND.get(ctx.lang)
    );
    rows.into_iter()
        .map(
            |(id, name, sessions, duration_value, unit, price, archived)| {
                Ok(TariffPlan {
                    id,
                    name,
                    sessions,
                    duration_value,
                    duration_unit: DurationUnit::from_code(&unit)?,
                    price: Money::from_db(price, ctx.currency)?,
                    archived,
                })
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::money::Currency;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    fn positive(value: i32) -> PositiveInt {
        PositiveInt::try_from(value).unwrap()
    }

    fn unlimited(id: TariffPlanId) -> TariffPlan {
        TariffPlan::new(
            id,
            name("Безлимит"),
            None,
            positive(12),
            DurationUnit::Months,
            Money::new(6_000_000, Currency::Rub),
        )
    }

    #[tokio::test]
    async fn save_stores_all_fields_and_audits_snapshot() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = TariffPlanId::generate();
        unlimited(id).save(&ctx, &mut tx).await.unwrap();

        let tariff = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(tariff, unlimited(id));
        assert_eq!(tariff.name(), "Безлимит");
        assert_eq!(tariff.sessions(), None);
        assert_eq!(tariff.duration_value(), 12);
        assert_eq!(tariff.duration_unit(), DurationUnit::Months);
        assert_eq!(tariff.price(), Money::new(6_000_000, Currency::Rub));
        assert!(!tariff.archived());
        let data: serde_json::Value = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE entity_type = 'subscription_tariff' AND entity_id = $1
             AND action_type = 'update'",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            data,
            json!({
                "name": "Безлимит",
                "sessions": null,
                "durationValue": 12,
                "durationUnit": "MONTHS",
                "price": {"minorUnits": 6_000_000, "currency": "RUB"},
                "archived": false,
            })
        );
    }

    #[tokio::test]
    async fn with_new_and_save_updates_fields_keeping_archive() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = TariffPlanId::generate();
        let tariff = unlimited(id);
        tariff.save(&ctx, &mut tx).await.unwrap();
        tariff.archive(&ctx, &mut tx).await.unwrap();

        by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new(
                name("Новое"),
                Some(positive(12)),
                positive(2),
                DurationUnit::Days,
                Money::new(550_000, Currency::Rub),
            )
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let tariff = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(tariff.name(), "Новое");
        assert_eq!(tariff.sessions(), Some(12));
        assert_eq!(tariff.duration_value(), 2);
        assert_eq!(tariff.duration_unit(), DurationUnit::Days);
        assert_eq!(tariff.price(), Money::new(550_000, Currency::Rub));
        assert!(tariff.archived());

        tariff.unarchive(&ctx, &mut tx).await.unwrap();
        assert!(!by_id(&ctx, &mut tx, id).await.unwrap().archived());
        let archives: Vec<serde_json::Value> = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE entity_id = $1 AND data ? 'archived'
             AND NOT data ? 'name' ORDER BY created_at, id",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            archives,
            [json!({"archived": true}), json!({"archived": false})]
        );
    }

    #[tokio::test]
    async fn unknown_or_foreign_tariff_is_not_found() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = TariffPlanId::generate();
        unlimited(id).save(&other, &mut tx).await.unwrap();

        let error = by_id(&ctx, &mut tx, id).await.unwrap_err();
        assert_eq!(error.code(), "TARIFF_NOT_FOUND");
        assert_eq!(
            error.to_string(),
            "TARIFF_NOT_FOUND: Тарифный план не найден"
        );
        let error = by_ids(&ctx, &mut tx, &[TariffPlanId::generate()])
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TARIFF_NOT_FOUND");
        assert!(by_ids(&ctx, &mut tx, &[]).await.unwrap().is_empty());

        let error = unlimited(id)
            .with_new(
                name("Чужой"),
                None,
                positive(1),
                DurationUnit::Days,
                Money::new(1, Currency::Rub),
            )
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TARIFF_NOT_FOUND");
        let tariff = by_id(&other, &mut tx, id).await.unwrap();
        assert_eq!(tariff.name(), "Безлимит");
        let audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE entity_id = $1 AND org_id = $2",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(audits, 0);
    }

    #[tokio::test]
    async fn price_must_be_non_negative_in_org_currency() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let priced = |price| {
            TariffPlan::new(
                TariffPlanId::generate(),
                name("Тариф"),
                None,
                positive(1),
                DurationUnit::Months,
                price,
            )
        };

        let errors = [
            Money::new(-1, Currency::Rub),
            Money::new(100, Currency::Usd),
        ];
        for price in errors {
            let error = priced(price).save(&ctx, &mut tx).await.unwrap_err();
            assert_eq!(error.code(), "TARIFF_PRICE_INVALID");
        }
        let free = priced(Money::new(0, Currency::Rub));
        free.save(&ctx, &mut tx).await.unwrap();
        assert!(
            by_id(&ctx, &mut tx, free.id())
                .await
                .unwrap()
                .price()
                .is_zero()
        );
    }
}
