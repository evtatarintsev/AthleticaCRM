//! Главная книга — аналог `domain/ledger` (`Ledger`, `LedgerEntry`, `LedgerEntries`); правила — `docs/ledger.md`.
//!
//! Счета создаются лениво, остатки вычисляются по проводкам. Книга — единственная точка записи своих таблиц и
//! хранимого баланса клиента `clients.balance` (колонка только для чтения, `docs/ledger.md`). Запись — [`Ledger`],
//! проверенная двойная запись — [`LedgerEntry`], шаблоны денежных событий — [`entries`].

pub mod entries;
mod entry;

pub use entry::{LedgerAccount, LedgerEntry, LedgerOwner, LedgerPosting, ledger_error};

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::LedgerKind;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{
    CashAccountId, CashArticleId, ClientId, EmployeeId, LedgerAccountId, LedgerTransactionId,
    SaleId,
};
use athletica_core::money::Money;
use athletica_core::values::{is_kotlin_whitespace, kotlin_trim};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

use entry::{kind_code, kind_from_code};

/// Аналитика записи сверх проводок — необязательные параметры `Ledger.record`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordDetails {
    /// Продажа операции.
    pub sale_id: Option<SaleId>,
    /// Комментарий.
    pub comment: Option<String>,
    /// Контрагент-сотрудник.
    pub counterparty_employee_id: Option<EmployeeId>,
    /// Контрагент текстом; вместе с сотрудником — `FINANCE_COUNTERPARTY_INVALID`.
    pub counterparty_text: Option<String>,
    /// Часть оплаты с аванса (`advance_used`); `None` — ноль.
    pub advance_used: Option<Money>,
}

/// Запись главной книги на момент [`Ledger::new`]: «сегодня» организации (дата сторно, запрет будущей даты,
/// текущий остаток) и момент записи операции `created_at` берутся из него, как `Ledger(calendar, clock)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ledger {
    /// Бизнес-момент операции.
    now: Timestamp,
}

impl Ledger {
    /// Главная книга на момент [now] (`Clock` реализации `XxxApi`).
    pub fn new(now: Timestamp) -> Self {
        Self { now }
    }

    /// Бизнес-момент книги: от него считают «сегодня» команды, записывающие в неё.
    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// Счёт главной книги владельца [owner] в организации [ctx]; создаётся при первом обращении. Владелец
    /// другой организации даёт `LEDGER_ACCOUNT_NOT_FOUND`, а не чужой счёт.
    pub async fn account(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        owner: LedgerOwner,
    ) -> Result<LedgerAccount, AppError> {
        let (cash, client, sale, article): (
            Option<CashAccountId>,
            Option<ClientId>,
            Option<SaleId>,
            Option<CashArticleId>,
        ) = match owner {
            LedgerOwner::Cash(id) => (Some(id), None, None, None),
            LedgerOwner::Advance(client_id) => (None, Some(client_id), None, None),
            LedgerOwner::Receivable { sale_id, client_id } => {
                (None, Some(client_id), Some(sale_id), None)
            }
            LedgerOwner::Income(id) | LedgerOwner::Expense(id) => (None, None, None, Some(id)),
            LedgerOwner::Revenue | LedgerOwner::Adjustment | LedgerOwner::Opening => {
                (None, None, None, None)
            }
        };
        let scope = match owner {
            LedgerOwner::Cash(_) => {
                "EXISTS (SELECT 1 FROM cash_accounts WHERE id = $3 AND org_id = $1)"
            }
            LedgerOwner::Advance(_) => {
                "EXISTS (SELECT 1 FROM clients WHERE id = $4 AND org_id = $1)"
            }
            LedgerOwner::Receivable { .. } => {
                "EXISTS (SELECT 1 FROM sales WHERE id = $5 AND client_id = $4 AND org_id = $1)"
            }
            LedgerOwner::Income(_) | LedgerOwner::Expense(_) => {
                "EXISTS (SELECT 1 FROM cash_articles WHERE id = $6 AND org_id = $1)"
            }
            LedgerOwner::Revenue | LedgerOwner::Adjustment | LedgerOwner::Opening => "true",
        };
        sqlx::query(&format!(
            "INSERT INTO ledger_accounts (org_id, kind, cash_account_id, client_id, sale_id, article_id)
             SELECT $1, $2, $3::uuid, $4::uuid, $5::uuid, $6::uuid WHERE {scope}
             ON CONFLICT ON CONSTRAINT uq_ledger_account_owner DO NOTHING"
        ))
        .bind(ctx.org_id)
        .bind(owner.kind())
        .bind(cash)
        .bind(client)
        .bind(sale)
        .bind(article)
        .execute(&mut *tx)
        .await?;
        let id: Option<LedgerAccountId> = sqlx::query_scalar(
            "SELECT id FROM ledger_accounts WHERE org_id = $1 AND kind = $2
             AND cash_account_id IS NOT DISTINCT FROM $3::uuid AND client_id IS NOT DISTINCT FROM $4::uuid
             AND sale_id IS NOT DISTINCT FROM $5::uuid AND article_id IS NOT DISTINCT FROM $6::uuid",
        )
        .bind(ctx.org_id)
        .bind(owner.kind())
        .bind(cash)
        .bind(client)
        .bind(sale)
        .bind(article)
        .fetch_optional(tx)
        .await?;
        let id = athletica_core::ensure_some!(id, ledger_error(ctx, "LEDGER_ACCOUNT_NOT_FOUND"));
        Ok(LedgerAccount { id, owner })
    }

    /// Блокирует клиентов-владельцев и счета аванса и долга из [accounts], каждых в порядке идентификаторов.
    /// Единый порядок «строка клиента → его счета» (так же блокируют команды оплат и продаж) предотвращает гонки
    /// проверок остатка и взаимные блокировки с записью `clients.balance`. Прочие счета не блокируются.
    pub async fn lock(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        accounts: &[LedgerAccount],
    ) -> Result<(), AppError> {
        let mut clients: Vec<Uuid> = accounts
            .iter()
            .filter_map(|it| match it.owner {
                LedgerOwner::Advance(client_id) | LedgerOwner::Receivable { client_id, .. } => {
                    Some(client_id.0)
                }
                _ => None,
            })
            .collect();
        clients.sort_unstable();
        clients.dedup();
        if clients.is_empty() {
            return Ok(());
        }
        sqlx::query(
            "SELECT 1 FROM clients WHERE org_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
        )
        .bind(ctx.org_id)
        .bind(&clients)
        .execute(&mut *tx)
        .await?;
        let mut ids: Vec<Uuid> = accounts
            .iter()
            .filter(|it| it.owner.is_client_balance())
            .map(|it| it.id.0)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let locked: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM ledger_accounts WHERE org_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
        )
        .bind(ctx.org_id)
        .bind(&ids)
        .fetch_all(tx)
        .await?;
        athletica_core::ensure!(
            locked.len() == ids.len(),
            ledger_error(ctx, "LEDGER_ACCOUNT_NOT_FOUND")
        );
        Ok(())
    }

    /// Остаток счёта [account] по проводкам с датой операции не позже [on].
    pub async fn balance_on(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        account: LedgerAccount,
        on: Date,
    ) -> Result<Money, AppError> {
        let amount: Option<Decimal> = sqlx::query_scalar(
            "SELECT COALESCE(SUM(p.amount) FILTER (WHERE t.occurred_on <= $3), 0) AS amount
             FROM ledger_accounts a LEFT JOIN ledger_postings p ON p.account_id = a.id
             LEFT JOIN ledger_transactions t ON t.id = p.transaction_id
             WHERE a.id = $1 AND a.org_id = $2 GROUP BY a.id",
        )
        .bind(account.id)
        .bind(ctx.org_id)
        .bind(on.to_sqlx())
        .fetch_optional(tx)
        .await?;
        let amount =
            athletica_core::ensure_some!(amount, ledger_error(ctx, "LEDGER_ACCOUNT_NOT_FOUND"));
        Money::from_db(amount, ctx.currency)
    }

    /// Текущий остаток счёта [account] на сегодняшнюю дату организации.
    pub async fn balance(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        account: LedgerAccount,
    ) -> Result<Money, AppError> {
        let today = self.today(ctx, tx).await?;
        self.balance_on(ctx, tx, account, today).await
    }

    /// Записывает проверенную запись [entry] датой [occurred_on] с аналитикой [details]. Кроме корректировки,
    /// запись не может увести аванс клиента в минус.
    pub async fn record(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        entry: &LedgerEntry,
        occurred_on: Date,
        details: RecordDetails,
    ) -> Result<LedgerTransactionId, AppError> {
        if entry.kind() == LedgerKind::Adjustment {
            let accounts: Vec<LedgerAccount> = entry.postings().iter().map(|p| p.account).collect();
            self.lock(ctx, tx, &accounts).await?;
        } else {
            self.validate_advance(ctx, tx, entry.postings()).await?;
        }
        self.persist(ctx, tx, entry, occurred_on, details, None)
            .await
    }

    /// Сторнирует транзакцию [id] сегодняшней датой с причиной [reason].
    pub async fn reverse(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: LedgerTransactionId,
        reason: &str,
    ) -> Result<LedgerTransactionId, AppError> {
        let mut ids = self.reverse_all(ctx, tx, &[id], reason).await?;
        ids.pop()
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("Сторно не записано")))
    }

    /// Сторнирует транзакции [ids] сегодняшней датой с причиной [reason] одной операцией. Аванс проверяется по
    /// итоговому набору сторно, поэтому порядок транзакций не важен.
    pub async fn reverse_all(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        ids: &[LedgerTransactionId],
        reason: &str,
    ) -> Result<Vec<LedgerTransactionId>, AppError> {
        athletica_core::ensure!(
            !reason.chars().all(is_kotlin_whitespace),
            ledger_error(ctx, "FINANCE_REASON_REQUIRED")
        );
        let mut plans = Vec::new();
        for id in ids {
            if !plans.iter().any(|plan: &ReversalPlan| plan.id == *id) {
                plans.push(self.reversal_plan(ctx, tx, *id).await?);
            }
        }
        let postings: Vec<LedgerPosting> = plans
            .iter()
            .flat_map(|plan| plan.entry.postings().iter().copied())
            .collect();
        let accounts: Vec<LedgerAccount> = postings.iter().map(|p| p.account).collect();
        self.lock(ctx, tx, &accounts).await?;
        for plan in &plans {
            let reversed: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM ledger_transactions WHERE reverses_id = $1 AND org_id = $2",
            )
            .bind(plan.id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *tx)
            .await?;
            athletica_core::ensure!(
                reversed.is_none(),
                ledger_error(ctx, "LEDGER_ALREADY_REVERSED")
            );
        }
        self.validate_advance(ctx, tx, &postings).await?;
        let today = self.today(ctx, tx).await?;
        let mut reversals = Vec::with_capacity(plans.len());
        for plan in plans {
            let details = RecordDetails {
                sale_id: plan.sale_id,
                comment: Some(kotlin_trim(reason).to_owned()),
                ..RecordDetails::default()
            };
            reversals.push(
                self.persist(ctx, tx, &plan.entry, today, details, Some(plan.id))
                    .await?,
            );
        }
        Ok(reversals)
    }

    /// Готовит сторно транзакции [id]: те же счета с обратными суммами. Сторно сторно запрещено.
    async fn reversal_plan(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: LedgerTransactionId,
    ) -> Result<ReversalPlan, AppError> {
        let original: Option<(String, Option<SaleId>)> = sqlx::query_as(
            "SELECT kind, sale_id FROM ledger_transactions WHERE id = $1 AND org_id = $2",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (kind, sale_id) = athletica_core::ensure_some!(
            original,
            ledger_error(ctx, "LEDGER_TRANSACTION_NOT_FOUND")
        );
        let kind = kind_from_code(&kind)?;
        athletica_core::ensure!(
            kind != LedgerKind::Reversal,
            ledger_error(ctx, "LEDGER_REVERSE_REVERSAL")
        );
        let rows: Vec<PostingRow> = sqlx::query_as(
            "SELECT a.id, a.kind, a.cash_account_id, a.client_id, a.sale_id, a.article_id, p.amount,
                    p.article_id AS posting_article_id
             FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id
             WHERE p.transaction_id = $1 AND a.org_id = $2 ORDER BY a.id",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut postings = Vec::with_capacity(rows.len());
        for row in rows {
            postings.push(LedgerPosting {
                account: LedgerAccount {
                    id: row.0,
                    owner: owner_of(&row)?,
                },
                amount: -Money::from_db(row.6, ctx.currency)?,
                article_id: row.7,
            });
        }
        Ok(ReversalPlan {
            id,
            entry: LedgerEntry::of(ctx, kind, postings)?,
            sale_id,
        })
    }

    /// Под блокировкой проверяет, что проводки [postings] не уводят аванс клиента в минус.
    async fn validate_advance(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        postings: &[LedgerPosting],
    ) -> Result<(), AppError> {
        let accounts: Vec<LedgerAccount> = postings.iter().map(|p| p.account).collect();
        self.lock(ctx, tx, &accounts).await?;
        let mut advances: Vec<(LedgerAccount, Vec<Money>)> = Vec::new();
        for posting in postings
            .iter()
            .filter(|p| matches!(p.account.owner, LedgerOwner::Advance(_)))
        {
            match advances
                .iter_mut()
                .find(|(account, _)| *account == posting.account)
            {
                Some((_, changes)) => changes.push(posting.amount),
                None => advances.push((posting.account, vec![posting.amount])),
            }
        }
        for (account, changes) in advances {
            let after = changes
                .into_iter()
                .fold(self.balance(ctx, tx, account).await?, |sum, it| sum + it);
            athletica_core::ensure!(
                !after.is_positive(),
                ledger_error(ctx, "FINANCE_INSUFFICIENT_ADVANCE")
            );
        }
        Ok(())
    }

    /// Сохраняет транзакцию и проводки записи [entry]; [reverses_id] задаёт исходную транзакцию сторно. Дата
    /// [occurred_on] не может быть в будущем, счета проводок должны принадлежать организации.
    async fn persist(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        entry: &LedgerEntry,
        occurred_on: Date,
        details: RecordDetails,
        reverses_id: Option<LedgerTransactionId>,
    ) -> Result<LedgerTransactionId, AppError> {
        let today = self.today(ctx, tx).await?;
        athletica_core::ensure!(
            occurred_on <= today,
            ledger_error(ctx, "FINANCE_FUTURE_DATE")
        );
        let text_blank = details
            .counterparty_text
            .as_deref()
            .is_none_or(|text| text.chars().all(is_kotlin_whitespace));
        athletica_core::ensure!(
            details.counterparty_employee_id.is_none() || text_blank,
            ledger_error(ctx, "FINANCE_COUNTERPARTY_INVALID")
        );
        for posting in entry.postings() {
            let account = self.account(ctx, tx, posting.account.owner).await?;
            athletica_core::ensure!(
                account == posting.account,
                ledger_error(ctx, "LEDGER_ACCOUNT_NOT_FOUND")
            );
        }
        if let Some(employee) = details.counterparty_employee_id {
            let found: Option<i32> =
                sqlx::query_scalar("SELECT 1 FROM employees WHERE id = $1 AND org_id = $2")
                    .bind(employee)
                    .bind(ctx.org_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            athletica_core::ensure!(
                found.is_some(),
                ledger_error(ctx, "FINANCE_COUNTERPARTY_INVALID")
            );
        }
        athletica_core::ensure!(
            details
                .advance_used
                .is_none_or(|it| it.currency == ctx.currency && !it.is_negative()),
            ledger_error(ctx, "FINANCE_AMOUNT_INVALID")
        );
        let id = LedgerTransactionId::generate();
        let kind = if reverses_id.is_none() {
            kind_code(entry.kind())
        } else {
            kind_code(LedgerKind::Reversal)
        };
        sqlx::query(
            "INSERT INTO ledger_transactions (id, org_id, kind, occurred_on, sale_id, reverses_id, comment,
                 created_by, counterparty_employee_id, counterparty_text, advance_used, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(kind)
        .bind(occurred_on.to_sqlx())
        .bind(details.sale_id)
        .bind(reverses_id)
        .bind(details.comment)
        .bind(ctx.employee.id)
        .bind(details.counterparty_employee_id)
        .bind(details.counterparty_text)
        .bind(
            details
                .advance_used
                .unwrap_or(Money::zero(ctx.currency))
                .to_db(),
        )
        .bind(self.now.to_sqlx())
        .execute(&mut *tx)
        .await
        .on_violation("ledger_transactions_reverses_id_key", || {
            ledger_error(ctx, "LEDGER_ALREADY_REVERSED")
        })?;
        for posting in entry.postings() {
            sqlx::query(
                "INSERT INTO ledger_postings (transaction_id, account_id, amount, article_id)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(posting.account.id)
            .bind(posting.amount.to_db())
            .bind(posting.article_id)
            .execute(&mut *tx)
            .await?;
        }
        self.update_client_balances(ctx, tx, entry).await?;
        Ok(id)
    }

    /// Переносит проводки [entry] по счетам аванса и долга в хранимый баланс клиентов (`clients.balance`).
    /// Это единственное место, где пишется колонка: она всегда равна `-SUM` таких проводок клиента. Строки
    /// клиентов к этому моменту уже заблокированы [`Self::lock`], до счетов.
    async fn update_client_balances(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        entry: &LedgerEntry,
    ) -> Result<(), AppError> {
        let mut changes: Vec<(ClientId, Money)> = Vec::new();
        for posting in entry.postings() {
            let client_id = match posting.account.owner {
                LedgerOwner::Advance(client_id) | LedgerOwner::Receivable { client_id, .. } => {
                    client_id
                }
                _ => continue,
            };
            match changes.iter_mut().find(|(id, _)| *id == client_id) {
                Some((_, change)) => *change = *change - posting.amount,
                None => changes.push((client_id, -posting.amount)),
            }
        }
        changes.sort_unstable_by_key(|(id, _)| *id);
        for (client_id, change) in changes.into_iter().filter(|(_, it)| !it.is_zero()) {
            sqlx::query("UPDATE clients SET balance = balance + $1 WHERE id = $2 AND org_id = $3")
                .bind(change.to_db())
                .bind(client_id)
                .bind(ctx.org_id)
                .execute(&mut *tx)
                .await?;
        }
        Ok(())
    }

    /// «Сегодня» организации на момент книги (`calendar.today()`).
    async fn today(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Date, AppError> {
        crate::org::today(ctx, tx, self.now).await
    }
}

/// Сторно транзакции [id]: обратная запись [entry] и продажа [sale_id] исходной операции.
struct ReversalPlan {
    /// Исходная транзакция.
    id: LedgerTransactionId,
    /// Обратная запись.
    entry: LedgerEntry,
    /// Продажа исходной операции.
    sale_id: Option<SaleId>,
}

/// Строка проводки сторнируемой транзакции: счёт (id, вид, аналитики), сумма и статья проводки.
type PostingRow = (
    LedgerAccountId,
    String,
    Option<CashAccountId>,
    Option<ClientId>,
    Option<SaleId>,
    Option<CashArticleId>,
    Decimal,
    Option<CashArticleId>,
);

/// Владелец счёта строки [row]; аналитика, которой нет у вида счёта, — ошибка сервера, как `asUuid` в Kotlin.
fn owner_of(row: &PostingRow) -> Result<LedgerOwner, AppError> {
    let missing = || AppError::Internal(anyhow::anyhow!("Счёт книги {} без аналитики", row.0.0));
    Ok(match row.1.as_str() {
        "cash" => LedgerOwner::Cash(row.2.ok_or_else(missing)?),
        "advance" => LedgerOwner::Advance(row.3.ok_or_else(missing)?),
        "receivable" => LedgerOwner::Receivable {
            sale_id: row.4.ok_or_else(missing)?,
            client_id: row.3.ok_or_else(missing)?,
        },
        "income" => LedgerOwner::Income(row.5.ok_or_else(missing)?),
        "expense" => LedgerOwner::Expense(row.5.ok_or_else(missing)?),
        "revenue" => LedgerOwner::Revenue,
        "adjustment" => LedgerOwner::Adjustment,
        _ => LedgerOwner::Opening,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;
    use jiff::civil::date;

    /// «Сейчас» тестов: в поясе организации по умолчанию это 20 ноября 2026, как `today` в `LedgerTest`.
    fn moment() -> Timestamp {
        "2026-11-20T09:00:00Z".parse().unwrap()
    }

    fn rub(minor: i64) -> Money {
        Money::new(minor, athletica_core::money::Currency::Rub)
    }

    /// Организация, сотрудник-автор и клиент — фикстура `LedgerTest`.
    async fn fixture(db: &TestDb) -> (EmployeeCtx, ClientId) {
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let client = ClientId::generate();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Client', 'MALE')",
        )
        .bind(client)
        .bind(ctx.org_id)
        .execute(&db.pool)
        .await
        .unwrap();
        (ctx, client)
    }

    /// Корректировка аванса на видимую сумму [visible] — `LedgerEntry.of(ADJUSTMENT, …)` тестов Kotlin.
    async fn adjust(
        ledger: &Ledger,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        client: ClientId,
        visible: i64,
        on: Date,
    ) -> Result<LedgerTransactionId, AppError> {
        let advance = ledger
            .account(ctx, tx, LedgerOwner::Advance(client))
            .await?;
        let adjustment = ledger.account(ctx, tx, LedgerOwner::Adjustment).await?;
        let entry = entries::adjustment(ctx, advance, adjustment, rub(visible))?;
        ledger
            .record(ctx, tx, &entry, on, RecordDetails::default())
            .await
    }

    #[tokio::test]
    async fn one_advance_account_per_client() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let first = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        let second = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        assert_eq!(first, second);
        assert_eq!(first.owner(), LedgerOwner::Advance(client));
    }

    #[tokio::test]
    async fn balance_on_date_includes_only_past_postings() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        adjust(&ledger, &ctx, &mut tx, client, 10_000, date(2026, 11, 1))
            .await
            .unwrap();
        adjust(&ledger, &ctx, &mut tx, client, -3_000, date(2026, 11, 5))
            .await
            .unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        for (day, balance) in [(3, -10_000), (5, -7_000)] {
            let on = ledger
                .balance_on(&ctx, &mut tx, advance, date(2026, 11, day))
                .await
                .unwrap();
            assert_eq!(on, rub(balance));
        }
        tx.commit().await.unwrap();
    }

    /// Блокировка счетов сначала берёт строку клиента: тот же порядок, что у команд оплат и продаж
    /// (`client_payments::lock_for_write`, `sales::lock_active`), иначе сторно пополнения и оплата из аванса
    /// того же клиента взаимно блокируются на записи `clients.balance`.
    #[tokio::test]
    async fn lock_takes_client_row_before_accounts() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let mut tx = db.pool.begin().await.unwrap();
        ledger.lock(&ctx, &mut tx, &[advance]).await.unwrap();
        let mut other = db.pool.begin().await.unwrap();
        let error = sqlx::query("SELECT 1 FROM clients WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(client)
            .execute(&mut *other)
            .await
            .unwrap_err();
        assert_eq!(
            error
                .as_database_error()
                .and_then(|it| it.code())
                .as_deref(),
            Some("55P03")
        );
    }

    #[tokio::test]
    async fn foreign_account_is_rejected() {
        let db = TestDb::new().await.unwrap();
        let (ctx, _) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let error = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(ClientId::generate()))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_ACCOUNT_NOT_FOUND");
        let forged = LedgerAccount {
            id: LedgerAccountId::generate(),
            owner: LedgerOwner::Revenue,
        };
        let error = ledger.balance(&ctx, &mut tx, forged).await.unwrap_err();
        assert_eq!(error.code(), "LEDGER_ACCOUNT_NOT_FOUND");
        let error = ledger
            .lock(
                &ctx,
                &mut tx,
                &[LedgerAccount {
                    owner: LedgerOwner::Advance(ClientId::generate()),
                    ..forged
                }],
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_ACCOUNT_NOT_FOUND");
    }

    #[tokio::test]
    async fn reversal_is_dated_today_and_keeps_historical_balance() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let id = adjust(&ledger, &ctx, &mut tx, client, 100, date(2026, 11, 1))
            .await
            .unwrap();
        let error = ledger.reverse(&ctx, &mut tx, id, " \t").await.unwrap_err();
        assert_eq!(error.code(), "FINANCE_REASON_REQUIRED");
        let reversal = ledger.reverse(&ctx, &mut tx, id, " Ошибка ").await.unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        assert_eq!(
            ledger
                .balance_on(&ctx, &mut tx, advance, date(2026, 11, 19))
                .await
                .unwrap(),
            rub(-100)
        );
        assert_eq!(
            ledger.balance(&ctx, &mut tx, advance).await.unwrap(),
            rub(0)
        );
        let row: (String, jiff_sqlx::Date, Option<Uuid>, Option<String>, Option<EmployeeId>) =
            sqlx::query_as(
                "SELECT kind, occurred_on, reverses_id, comment, created_by FROM ledger_transactions WHERE id = $1",
            )
            .bind(reversal)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(row.0, "reversal");
        assert_eq!(row.1.to_jiff(), date(2026, 11, 20));
        assert_eq!(row.2, Some(id.0));
        assert_eq!(row.3.as_deref(), Some("Ошибка"));
        assert_eq!(row.4, Some(ctx.employee.id));
        let error = ledger
            .reverse(&ctx, &mut tx, id, "Повтор")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_ALREADY_REVERSED");
        let error = ledger
            .reverse(&ctx, &mut tx, reversal, "Ошибка")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_REVERSE_REVERSAL");
        let error = ledger
            .reverse(&ctx, &mut tx, LedgerTransactionId::generate(), "Ошибка")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEDGER_TRANSACTION_NOT_FOUND");
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    async fn future_date_is_rejected_without_record() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let error = adjust(&ledger, &ctx, &mut tx, client, 100, date(2026, 11, 21))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "FINANCE_FUTURE_DATE");
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM ledger_transactions")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn only_adjustment_may_overdraw_advance() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let cash_account = CashAccountId::generate();
        sqlx::query(
            "INSERT INTO cash_accounts (id, org_id, name, kind) VALUES ($1, $2, 'Касса', 'cash')",
        )
        .bind(cash_account)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        let article: CashArticleId = sqlx::query_scalar(
            "INSERT INTO cash_articles (org_id, name, direction, system_code)
             VALUES ($1, 'Возвраты клиентам', 'expense', 'client_refunds') RETURNING id",
        )
        .bind(ctx.org_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        let cash = ledger
            .account(&ctx, &mut tx, LedgerOwner::Cash(cash_account))
            .await
            .unwrap();
        let payout = entries::payout(&ctx, advance, cash, rub(100), article).unwrap();
        let today = date(2026, 11, 20);
        let error = ledger
            .record(&ctx, &mut tx, &payout, today, RecordDetails::default())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        adjust(&ledger, &ctx, &mut tx, client, -500, today)
            .await
            .unwrap();
        assert_eq!(
            ledger.balance(&ctx, &mut tx, advance).await.unwrap(),
            rub(500)
        );
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    async fn reversal_checks_advance_by_whole_set() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let cash_account = CashAccountId::generate();
        sqlx::query(
            "INSERT INTO cash_accounts (id, org_id, name, kind) VALUES ($1, $2, 'Касса', 'cash')",
        )
        .bind(cash_account)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .unwrap();
        let article: CashArticleId = sqlx::query_scalar(
            "INSERT INTO cash_articles (org_id, name, direction, system_code)
             VALUES ($1, 'Возвраты клиентам', 'expense', 'client_refunds') RETURNING id",
        )
        .bind(ctx.org_id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let today = date(2026, 11, 20);
        let top_up = adjust(&ledger, &ctx, &mut tx, client, 100, today)
            .await
            .unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        let cash = ledger
            .account(&ctx, &mut tx, LedgerOwner::Cash(cash_account))
            .await
            .unwrap();
        let payout = entries::payout(&ctx, advance, cash, rub(100), article).unwrap();
        let payout = ledger
            .record(&ctx, &mut tx, &payout, today, RecordDetails::default())
            .await
            .unwrap();
        let error = ledger
            .reverse(&ctx, &mut tx, top_up, "Ошибка")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        let reversals = ledger
            .reverse_all(&ctx, &mut tx, &[top_up, payout, top_up], "Ошибка")
            .await
            .unwrap();
        assert_eq!(reversals.len(), 2);
        assert_eq!(
            ledger.balance(&ctx, &mut tx, advance).await.unwrap(),
            rub(0)
        );
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    async fn counterparty_and_advance_used_are_checked() {
        let db = TestDb::new().await.unwrap();
        let (ctx, client) = fixture(&db).await;
        let ledger = Ledger::new(moment());
        let mut tx = db.pool.begin().await.unwrap();
        let advance = ledger
            .account(&ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        let adjustment = ledger
            .account(&ctx, &mut tx, LedgerOwner::Adjustment)
            .await
            .unwrap();
        let entry = entries::adjustment(&ctx, advance, adjustment, rub(100)).unwrap();
        let today = date(2026, 11, 20);
        let cases = [
            (
                RecordDetails {
                    counterparty_employee_id: Some(ctx.employee.id),
                    counterparty_text: Some("Иван".into()),
                    ..RecordDetails::default()
                },
                "FINANCE_COUNTERPARTY_INVALID",
            ),
            (
                RecordDetails {
                    counterparty_employee_id: Some(EmployeeId::generate()),
                    ..RecordDetails::default()
                },
                "FINANCE_COUNTERPARTY_INVALID",
            ),
            (
                RecordDetails {
                    advance_used: Some(rub(-1)),
                    ..RecordDetails::default()
                },
                "FINANCE_AMOUNT_INVALID",
            ),
        ];
        for (details, code) in cases {
            let error = ledger
                .record(&ctx, &mut tx, &entry, today, details)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code);
        }
        let details = RecordDetails {
            counterparty_employee_id: Some(ctx.employee.id),
            advance_used: Some(rub(30)),
            comment: Some("Комментарий".into()),
            ..RecordDetails::default()
        };
        let id = ledger
            .record(&ctx, &mut tx, &entry, today, details)
            .await
            .unwrap();
        let used: Decimal =
            sqlx::query_scalar("SELECT advance_used FROM ledger_transactions WHERE id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(Money::from_db(used, ctx.currency).unwrap(), rub(30));
        tx.commit().await.unwrap();
    }

    /// Хранимый баланс клиента фикстуры [p] и тот же баланс, посчитанный по проводкам.
    async fn client_balances(p: &crate::testing::FinanceFixture) -> (Money, Money) {
        let (stored, posted): (Decimal, Decimal) = sqlx::query_as(
            "SELECT c.balance, -COALESCE((SELECT SUM(p.amount) FROM ledger_accounts a
                 JOIN ledger_postings p ON p.account_id = a.id
                 WHERE a.client_id = c.id AND a.kind IN ('advance', 'receivable')), 0)
             FROM clients c WHERE c.id = $1",
        )
        .bind(p.client)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        let currency = p.f.ctx.currency;
        (
            Money::from_db(stored, currency).unwrap(),
            Money::from_db(posted, currency).unwrap(),
        )
    }

    #[tokio::test]
    async fn stored_client_balance_follows_postings() {
        use crate::testing::{FinanceFixture, advance_payment, cash_payment};
        let p = FinanceFixture::new().await.unwrap();
        let rub = |minor| Money::new(minor, p.f.ctx.currency);
        let expect = async |minor: i64| {
            let (stored, posted) = client_balances(&p).await;
            assert_eq!(stored, posted);
            assert_eq!(stored, rub(minor));
        };
        expect(0).await;
        let sale = p.sale(rub(450_000)).await.unwrap();
        expect(-450_000).await;
        let top_up = p
            .pay(None, cash_payment(p.cash, rub(200_000)))
            .await
            .unwrap()
            .unwrap();
        expect(-250_000).await;
        let from_advance = p
            .pay(Some(sale), advance_payment(rub(200_000)))
            .await
            .unwrap()
            .unwrap();
        expect(-250_000).await;
        let ledger = FinanceFixture::ledger().unwrap();
        for id in [from_advance, top_up] {
            p.attempt(async |tx| ledger.reverse(&p.f.ctx, tx, id, "Ошибка").await)
                .await
                .unwrap()
                .unwrap();
        }
        expect(-450_000).await;
    }

    #[tokio::test]
    async fn rejected_record_keeps_stored_client_balance() {
        use crate::testing::{FinanceFixture, advance_payment, cash_payment};
        let p = FinanceFixture::new().await.unwrap();
        let rub = |minor| Money::new(minor, p.f.ctx.currency);
        let top_up = p
            .pay(None, cash_payment(p.cash, rub(10_000)))
            .await
            .unwrap()
            .unwrap();
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| ledger.reverse(&p.f.ctx, tx, top_up, "Ошибка").await)
            .await
            .unwrap()
            .unwrap();
        let again = p
            .attempt(async |tx| ledger.reverse(&p.f.ctx, tx, top_up, "Повтор").await)
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(again.code(), "LEDGER_ALREADY_REVERSED");
        let overdraw = p
            .pay(None, advance_payment(rub(5_000)))
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(overdraw.code(), "FINANCE_INSUFFICIENT_ADVANCE");
        let mut tx = p.f.db.pool.begin().await.unwrap();
        let ctx = &p.f.ctx;
        let advance = ledger
            .account(ctx, &mut tx, LedgerOwner::Advance(p.client))
            .await
            .unwrap();
        let adjustment = ledger
            .account(ctx, &mut tx, LedgerOwner::Adjustment)
            .await
            .unwrap();
        let entry = entries::adjustment(ctx, advance, adjustment, rub(7_000)).unwrap();
        ledger
            .record(
                ctx,
                &mut tx,
                &entry,
                FinanceFixture::today(),
                RecordDetails::default(),
            )
            .await
            .unwrap();
        drop(tx);
        let (stored, posted) = client_balances(&p).await;
        assert_eq!(stored, posted);
        assert_eq!(stored, rub(0));
    }
}
