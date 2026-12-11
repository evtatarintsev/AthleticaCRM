//! Команды `admin org` — аналог `FindCommand`, `CreditCommand`, `DebitCommand`, `SeedCommand` и `OrgSearch`
//! Kotlin: поиск организаций без контекста запроса, корректировка баланса и демо-наполнение.

use athletica_core::auth::SystemCtx;
use athletica_core::clock::{Clock, SystemClock};
use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use athletica_core::lang::Lang;
use athletica_core::money::{Currency, Money};
use athletica_core::values::kotlin_trim;
use clap::Subcommand;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use sqlx::PgPool;

use super::app_error;
use crate::demo::{self, DemoProfile, DemoRandom, DemoSummary};

/// Операции над организациями.
#[derive(Debug, Subcommand)]
pub enum OrgCommand {
    /// Найти организации по названию или логину владельца.
    Find {
        /// Поисковый запрос.
        #[arg(value_name = "query", required = true)]
        queries: Vec<String>,
    },
    /// Зачислить средства на баланс организации.
    Credit {
        /// UUID или название организации.
        #[arg(value_name = "org")]
        org: String,
        /// Сумма зачисления в основных единицах валюты.
        #[arg(value_name = "amount")]
        amount: Decimal,
        /// Описание операции.
        #[arg(long)]
        description: String,
    },
    /// Списать средства с баланса организации.
    Debit {
        /// UUID или название организации.
        #[arg(value_name = "org")]
        org: String,
        /// Сумма списания в основных единицах валюты.
        #[arg(value_name = "amount")]
        amount: Decimal,
        /// Описание операции.
        #[arg(long)]
        description: String,
    },
    /// Наполнить пустую организацию демонстрационными данными.
    Seed {
        /// UUID или название организации.
        #[arg(value_name = "org")]
        org: String,
        /// Профиль объёма: small, medium или large.
        #[arg(long, value_enum, default_value = "small", hide_possible_values = true)]
        size: DemoProfile,
        /// Зерно генератора; одно зерно даёт одинаковые данные.
        #[arg(long, default_value_t = 1)]
        seed: i32,
    },
}

/// Выполняет команду [command] над базой [db].
pub(super) async fn run(db: &PgPool, command: OrgCommand) -> anyhow::Result<()> {
    match command {
        OrgCommand::Find { queries } => {
            for query in &queries {
                match find(db, query).await {
                    Err(err) => eprintln!("Ошибка при поиске \"{query}\": {err}"),
                    Ok(found) if found.is_empty() => println!("Не найдено: {query}"),
                    Ok(found) => {
                        println!("Результаты для \"{query}\":");
                        found.iter().for_each(|it| println!("{}", it.describe()));
                    }
                }
            }
            Ok(())
        }
        OrgCommand::Credit {
            org,
            amount,
            description,
        } => adjust(db, &org, amount, &description).await,
        OrgCommand::Debit {
            org,
            amount,
            description,
        } => adjust(db, &org, -amount, &description).await,
        OrgCommand::Seed { org, size, seed } => {
            let info = resolve(db, &org).await?;
            println!("Организация: {} ({})", info.name, info.id);
            let mut tx = db.begin().await?;
            let summary = fill(&mut tx, info.id, size, seed)
                .await
                .map_err(app_error)?;
            tx.commit().await?;
            println!(
                "Клиентов: {}, групп: {}, занятий: {}, продаж: {}",
                summary.clients, summary.groups, summary.sessions, summary.sales
            );
            println!("Списания по посещениям применит воркер событий запущенного сервера.");
            Ok(())
        }
    }
}

/// Организация для административных операций (`OrgInfo`).
struct OrgInfo {
    /// Идентификатор.
    id: OrgId,
    /// Название.
    name: String,
    /// Валюта организации.
    currency: Currency,
    /// Логин владельца.
    owner_login: String,
}

impl OrgInfo {
    /// Описание организации в одну строку для вывода (`OrgInfo.describe`).
    fn describe(&self) -> String {
        format!(
            "  {}  {}  (владелец: {}, валюта: {})",
            self.id,
            self.name,
            self.owner_login,
            self.currency.code()
        )
    }
}

/// Организации с действующим владельцем-пользователем; продолжение — условие отбора.
const ORGS: &str = "SELECT o.id, o.name, o.currency, u.login FROM organizations o
     JOIN employees e ON e.org_id = o.id AND e.is_owner AND e.user_id IS NOT NULL AND e.blocked_at IS NULL
     JOIN users u ON u.id = e.user_id";

/// Строка организации из запроса [`ORGS`].
type OrgRow = (OrgId, String, String, String);

/// Организация из строки [row].
fn org_info((id, name, currency, owner_login): OrgRow) -> Result<OrgInfo, AppError> {
    Ok(OrgInfo {
        id,
        name,
        currency: Currency::from_code(kotlin_trim(&currency))?,
        owner_login,
    })
}

/// Организации, у которых название или логин владельца содержит [query] без учёта регистра (`OrgSearch.find`).
async fn find(db: &PgPool, query: &str) -> Result<Vec<OrgInfo>, AppError> {
    let rows: Vec<OrgRow> = sqlx::query_as(&format!(
        "{ORGS} WHERE o.name ILIKE '%' || $1 || '%' OR u.login ILIKE '%' || $1 || '%' ORDER BY o.name"
    ))
    .bind(query)
    .fetch_all(db)
    .await?;
    rows.into_iter().map(org_info).collect()
}

/// Организация по указанию [org] — UUID (точное совпадение) или название и логин владельца
/// (`OrgSearch.resolve`, `resolveOrg`). Нет ни одной или несколько — ошибка, во втором случае со списком.
async fn resolve(db: &PgPool, org: &str) -> anyhow::Result<OrgInfo> {
    let mut found = match athletica_core::ids::parse_uuid(org) {
        Some(id) => {
            let row: Option<OrgRow> = sqlx::query_as(&format!("{ORGS} WHERE o.id = $1"))
                .bind(id)
                .fetch_optional(db)
                .await?;
            row.map(org_info).transpose()?.into_iter().collect()
        }
        None => find(db, org).await?,
    };
    match found.len() {
        0 => anyhow::bail!("Организация не найдена: {org}"),
        1 => Ok(found.remove(0)),
        _ => anyhow::bail!(
            "Найдено несколько организаций. Укажите UUID из списка:\n{}",
            found
                .iter()
                .map(OrgInfo::describe)
                .collect::<Vec<_>>()
                .join("\n")
        ),
    }
}

/// Корректирует баланс организации [org] на [amount] основных единиц её валюты (положительная — зачисление,
/// отрицательная — списание) с описанием [description] и печатает итог (`adjustOrgBalance`).
async fn adjust(db: &PgPool, org: &str, amount: Decimal, description: &str) -> anyhow::Result<()> {
    let info = resolve(db, org).await?;
    println!("Организация: {} ({})", info.name, info.id);
    let amount = Money::new(minor_units(amount, info.currency)?, info.currency);
    let ctx = SystemCtx {
        org_id: info.id,
        currency: info.currency,
    };
    let mut tx = db.begin().await?;
    let balance = domain::org_balance::adjust(&ctx, &mut tx, amount, description)
        .await
        .map_err(app_error)?;
    tx.commit().await?;
    let sign = if amount.is_positive() { "+" } else { "" };
    println!("Корректировка: {sign}{}", amount.formatted());
    println!("Новый баланс:  {}", balance.formatted());
    Ok(())
}

/// Сумма [amount] в минорных единицах валюты [currency] с округлением половины вверх, как `roundToLong` Kotlin.
fn minor_units(amount: Decimal, currency: Currency) -> anyhow::Result<i64> {
    Decimal::from(10_i64.pow(currency.fraction_digits()))
        .checked_mul(amount)
        .and_then(|it| it.checked_add(Decimal::new(5, 1)))
        .and_then(|it| it.floor().to_i64())
        .ok_or_else(|| anyhow::anyhow!("Сумма вне допустимого диапазона: {amount}"))
}

/// Наполняет организацию [org_id] профилем [size] с зерном [seed] от имени владельца на сегодняшнюю дату
/// организации по системным часам (`SeedCommand`; у CLI нет часов стенда).
async fn fill(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    org_id: OrgId,
    size: DemoProfile,
    seed: i32,
) -> Result<DemoSummary, AppError> {
    let clock = SystemClock;
    let ctx = demo::owner_ctx(tx, org_id, Lang::Ru).await?;
    let today = domain::org::today(&ctx, tx, clock.now()).await?;
    let mut random = DemoRandom::new(i64::from(seed));
    demo::fill(&ctx, tx, &clock, size, &mut random, today).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Округление половины вверх для обоих знаков, как `Math.round`.
    #[test]
    fn minor_units_round_half_up() {
        let units = |value: &str| minor_units(value.parse().unwrap(), Currency::Rub).unwrap();
        assert_eq!(units("1000"), 100_000);
        assert_eq!(units("250.50"), 25_050);
        assert_eq!(units("0.005"), 1);
        assert_eq!(units("-0.005"), 0);
        assert_eq!(units("-250.506"), -25_051);
        assert!(minor_units(Decimal::MAX, Currency::Rub).is_err());
    }
}
