//! Каталог тарифных планов абонементов для экрана настроек — аналог `TariffPlans.list` и `toSchema` из
//! `TariffsRoutes.kt`.

use api::generated::models::{TariffPlanListResponse, TariffPlanSchema};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::DurationUnit;
use athletica_core::errors::AppError;
use athletica_core::ids::TariffPlanId;
use athletica_core::money::Money;
use rust_decimal::Decimal;
use sqlx::PgConnection;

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

/// Тарифы организации [ctx]: активные по названию, затем — при [include_archived] — архивные по названию.
pub async fn list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    include_archived: bool,
) -> Result<TariffPlanListResponse, AppError> {
    let rows: Vec<TariffRow> = sqlx::query_as(
        "SELECT id, name, sessions_count, duration_value, duration_unit, price, is_archived
             FROM subscription_tariffs
             WHERE org_id = $1 AND (is_archived = false OR $2)
             ORDER BY is_archived, name",
    )
    .bind(ctx.org_id)
    .bind(include_archived)
    .fetch_all(conn)
    .await?;
    let tariffs = rows
        .into_iter()
        .map(
            |(id, name, sessions, duration_value, unit, price, archived)| {
                Ok(TariffPlanSchema {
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
        .collect::<Result<_, AppError>>()?;
    Ok(TariffPlanListResponse { tariffs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::money::Currency;
    use athletica_core::testing::TestDb;

    async fn insert(db: &TestDb, ctx: &EmployeeCtx, name: &str, archived: bool) {
        sqlx::query(
            "INSERT INTO subscription_tariffs
                 (org_id, name, sessions_count, duration_value, duration_unit, price, is_archived)
             VALUES ($1, $2, 8, 1, 'MONTHS', 4500.50, $3)",
        )
        .bind(ctx.org_id)
        .bind(name)
        .bind(archived)
        .execute(&db.pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn list_shows_own_tariffs_archived_last_on_request() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        insert(&db, &ctx, "Утро", false).await;
        insert(&db, &ctx, "Архив", true).await;
        insert(&db, &ctx, "Вечер", false).await;
        insert(&db, &other, "Чужой", false).await;
        let mut conn = db.pool.acquire().await.unwrap();

        let active = list(&ctx, &mut conn, false).await.unwrap();
        let names: Vec<&str> = active.tariffs.iter().map(|it| it.name.as_str()).collect();
        assert_eq!(names, ["Вечер", "Утро"]);
        let first = &active.tariffs[0];
        assert_eq!(first.sessions, Some(8));
        assert_eq!(first.duration_value, 1);
        assert_eq!(first.duration_unit, DurationUnit::Months);
        assert_eq!(first.price, Money::new(450_050, Currency::Rub));
        assert!(!first.archived);

        let all = list(&ctx, &mut conn, true).await.unwrap();
        let names: Vec<(&str, bool)> = all
            .tariffs
            .iter()
            .map(|it| (it.name.as_str(), it.archived))
            .collect();
        assert_eq!(names, [("Вечер", false), ("Утро", false), ("Архив", true)]);
    }
}
