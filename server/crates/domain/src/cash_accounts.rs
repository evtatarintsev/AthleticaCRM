//! Кассы и статьи ДДС — аналог `CashAccounts`/`CashArticles`: поиск и проверки, которые требуют операции с
//! деньгами (`byId`, `activeById`, `system`, доступ к кассам транзакций), и справочники — сохранение и архив касс
//! ([`save`], [`archive`]) и статей ([`save_article`], [`archive_article`]). Журнала действий у справочников нет,
//! как в Kotlin.

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{CashAccountKind, CashDirection, LedgerKind, db_code, from_db_code};
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{BranchId, CashAccountId, CashArticleId, LedgerTransactionId};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::values::kotlin_trim;
use i18n::finance::{CASH_ACCOUNT_NAME_TAKEN, CASH_ARTICLE_NAME_TAKEN};
use jiff::civil::Date;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::client_payments::require;
use crate::ledger::{Ledger, LedgerOwner, RecordDetails, entries, ledger_error};

/// Касса организации (`CashAccount`) — поля, которые проверяют операции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CashAccount {
    /// Филиал кассы; `None` — касса всей организации.
    pub branch_id: Option<BranchId>,
    /// Касса в архиве.
    pub archived: bool,
}

/// Касса [id] организации (`CashAccounts.byId`): нет — `CASH_ACCOUNT_NOT_FOUND`, касса недоступного сотруднику
/// филиала — `CASH_ACCOUNT_ACCESS_DENIED`.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashAccountId,
) -> Result<CashAccount, AppError> {
    let row: Option<(Option<BranchId>, bool)> = sqlx::query_as(
        "SELECT branch_id, archived FROM cash_accounts WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (branch_id, archived) =
        athletica_core::ensure_some!(row, ledger_error(ctx, "CASH_ACCOUNT_NOT_FOUND"));
    athletica_core::ensure!(
        branch_id.is_none_or(|it| ctx.employee.has_access_to(it)),
        ledger_error(ctx, "CASH_ACCOUNT_ACCESS_DENIED")
    );
    Ok(CashAccount {
        branch_id,
        archived,
    })
}

/// Проверяет, что касса [id] организации есть, доступна сотруднику (касса филиала — при доступе к нему) и не в
/// архиве, и блокирует её от архивации до конца транзакции (`CashAccounts.activeById`): `CASH_ACCOUNT_NOT_FOUND`,
/// `CASH_ACCOUNT_ACCESS_DENIED`, `CASH_ACCOUNT_ARCHIVED`.
pub async fn ensure_active(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashAccountId,
) -> Result<(), AppError> {
    sqlx::query("SELECT id FROM cash_accounts WHERE id = $1 AND org_id = $2 FOR SHARE")
        .bind(id)
        .bind(ctx.org_id)
        .fetch_optional(&mut *tx)
        .await?;
    let account = by_id(ctx, tx, id).await?;
    athletica_core::ensure!(
        !account.archived,
        ledger_error(ctx, "CASH_ACCOUNT_ARCHIVED")
    );
    Ok(())
}

/// Проверяет доступ сотрудника ко всем кассам транзакций [ids] (`requireTransactionCashAccess`): сторно доступно
/// и для архивной кассы, но не для кассы недоступного филиала.
pub async fn ensure_transactions_access(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[LedgerTransactionId],
) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = ids.iter().map(|it| it.0).collect();
    let cash_ids: Vec<CashAccountId> = sqlx::query_scalar(
        "SELECT DISTINCT a.cash_account_id FROM ledger_postings p
         JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'cash' AND a.org_id = $1
         JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = $1 WHERE t.id = ANY($2)",
    )
    .bind(ctx.org_id)
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    for id in cash_ids {
        by_id(ctx, tx, id).await?;
    }
    Ok(())
}

/// Статья ДДС (`CashArticle`) — поля, которые проверяют кассовые операции.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashArticle {
    /// Группа статьи; `None` — статья верхнего уровня.
    pub parent_id: Option<CashArticleId>,
    /// Направление движения денег.
    pub direction: CashDirection,
    /// Статья — группа.
    pub is_group: bool,
    /// Код системной статьи.
    pub system_code: Option<String>,
    /// Статья в архиве.
    pub archived: bool,
}

/// Строка статьи: группа, направление, признак группы, системный код, архив.
type ArticleRow = (Option<CashArticleId>, String, bool, Option<String>, bool);

/// Статья [id] организации (`CashArticles.byId`); нет — `CASH_ARTICLE_NOT_FOUND`.
pub async fn article_by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashArticleId,
) -> Result<CashArticle, AppError> {
    let row: Option<ArticleRow> = sqlx::query_as(
        "SELECT parent_id, direction, is_group, system_code, archived FROM cash_articles WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (parent_id, direction, is_group, system_code, archived) =
        athletica_core::ensure_some!(row, ledger_error(ctx, "CASH_ARTICLE_NOT_FOUND"));
    Ok(CashArticle {
        parent_id,
        direction: from_db_code(&direction.to_uppercase())?,
        is_group,
        system_code,
        archived,
    })
}

/// Системная статья организации с кодом [code] (`CashArticles.system`); нет — `CASH_ARTICLE_NOT_FOUND`.
pub async fn system_article(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    code: &str,
) -> Result<CashArticleId, AppError> {
    let id: Option<CashArticleId> =
        sqlx::query_scalar("SELECT id FROM cash_articles WHERE org_id = $1 AND system_code = $2")
            .bind(ctx.org_id)
            .bind(code)
            .fetch_optional(tx)
            .await?;
    Ok(athletica_core::ensure_some!(
        id,
        ledger_error(ctx, "CASH_ARTICLE_NOT_FOUND")
    ))
}

/// Касса для [`save`]: новая или изменение существующей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveCashAccount {
    /// Идентификатор кассы.
    pub id: CashAccountId,
    /// Название; пробелы по краям обрезаются.
    pub name: String,
    /// Вид кассы.
    pub kind: CashAccountKind,
    /// Филиал кассы; `None` — касса всей организации.
    pub branch_id: Option<BranchId>,
    /// Начальный остаток — только при создании.
    pub opening_balance: Option<Money>,
    /// Дата начального остатка — только при создании; `None` — «сегодня» книги.
    pub opening_on: Option<Date>,
}

/// Название справочника [name] без пробелов по краям: пустое или длиннее 255 символов UTF-16 —
/// `FINANCE_NAME_REQUIRED` (`name.isNotBlank() && name.trim().length <= 255`).
fn catalog_name<'a>(ctx: &EmployeeCtx, name: &'a str) -> Result<&'a str, AppError> {
    let name = kotlin_trim(name);
    athletica_core::ensure!(
        !name.is_empty() && name.encode_utf16().count() <= 255,
        ledger_error(ctx, "FINANCE_NAME_REQUIRED")
    );
    Ok(name)
}

/// Создаёт кассу [account] или изменяет существующую (`CashAccounts.save`); нужно право `CAN_MANAGE_FINANCE`.
/// Начальный остаток записывается книгой [ledger] проводкой «ввод остатков» только при создании; дата остатка
/// не позже «сегодня» книги.
pub async fn save(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ledger: &Ledger,
    account: &SaveCashAccount,
) -> Result<(), AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    let name = catalog_name(ctx, &account.name)?;
    if let Some(branch_id) = account.branch_id {
        athletica_core::ensure!(
            ctx.employee.has_access_to(branch_id),
            ledger_error(ctx, "CASH_ACCOUNT_ACCESS_DENIED")
        );
        let branch: Option<BranchId> =
            sqlx::query_scalar("SELECT id FROM branches WHERE id = $1 AND org_id = $2")
                .bind(branch_id)
                .bind(ctx.org_id)
                .fetch_optional(&mut *tx)
                .await?;
        athletica_core::ensure!(branch.is_some(), ledger_error(ctx, "BRANCH_NOT_FOUND"));
    }
    let exists: Option<CashAccountId> =
        sqlx::query_scalar("SELECT id FROM cash_accounts WHERE id = $1 AND org_id = $2 FOR UPDATE")
            .bind(account.id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *tx)
            .await?;
    let kind = db_code(account.kind).to_lowercase();
    if exists.is_some() {
        by_id(ctx, tx, account.id).await?;
        athletica_core::ensure!(
            account.opening_balance.is_none() && account.opening_on.is_none(),
            ledger_error(ctx, "CASH_OPENING_ONLY_ON_CREATE")
        );
        sqlx::query(
            "UPDATE cash_accounts SET name = $3, kind = $4, branch_id = $5 WHERE id = $1 AND org_id = $2",
        )
        .bind(account.id)
        .bind(ctx.org_id)
        .bind(name)
        .bind(&kind)
        .bind(account.branch_id)
        .execute(&mut *tx)
        .await
        .on_violation("uq_cash_accounts_name", || account_name_taken(ctx))?;
        return Ok(());
    }
    athletica_core::ensure!(
        account
            .opening_balance
            .is_none_or(|it| it.currency == ctx.currency),
        ledger_error(ctx, "LEDGER_CURRENCY_MISMATCH")
    );
    let today = crate::org::today(ctx, tx, ledger.now()).await?;
    let date = account.opening_on.unwrap_or(today);
    athletica_core::ensure!(date <= today, ledger_error(ctx, "FINANCE_FUTURE_DATE"));
    sqlx::query(
        "INSERT INTO cash_accounts (id, org_id, name, kind, branch_id) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(account.id)
    .bind(ctx.org_id)
    .bind(name)
    .bind(&kind)
    .bind(account.branch_id)
    .execute(&mut *tx)
    .await
    .on_violation("uq_cash_accounts_name", || account_name_taken(ctx))
    .on_violation("cash_accounts_pkey", || {
        ledger_error(ctx, "CASH_ACCOUNT_NOT_FOUND")
    })?;
    if let Some(opening) = account.opening_balance.filter(|it| !it.is_zero()) {
        let cash = ledger
            .account(ctx, tx, LedgerOwner::Cash(account.id))
            .await?;
        let offset = ledger.account(ctx, tx, LedgerOwner::Opening).await?;
        let entry = entries::cash(ctx, LedgerKind::Opening, cash, offset, opening, None)?;
        ledger
            .record(ctx, tx, &entry, date, RecordDetails::default())
            .await?;
    }
    Ok(())
}

/// Переводит кассу [id] в архив или возвращает из него по флагу [archived] (`CashAccounts.archive`); нужно право
/// `CAN_MANAGE_FINANCE` и доступ к кассе.
pub async fn archive(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashAccountId,
    archived: bool,
) -> Result<(), AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    by_id(ctx, tx, id).await?;
    sqlx::query("UPDATE cash_accounts SET archived = $1 WHERE id = $2 AND org_id = $3")
        .bind(archived)
        .bind(id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .on_violation("uq_cash_accounts_name", || account_name_taken(ctx))?;
    Ok(())
}

/// Ошибка занятого названия кассы.
fn account_name_taken(ctx: &EmployeeCtx) -> AppError {
    AppError::domain(
        "CASH_ACCOUNT_NAME_TAKEN",
        CASH_ACCOUNT_NAME_TAKEN.get(ctx.lang),
    )
}

/// Создаёт статью [id] или изменяет существующую (`CashArticles.save`): название [name], направление
/// [direction], группа [parent_id] и признак группы [is_group]; нужно право `CAN_MANAGE_FINANCE`. Дерево — не
/// глубже двух уровней; направление и признак группы у статьи с движениями не меняются: иначе ДДС прошлых
/// периодов изменил бы знак или разнёс суммы на группу.
pub async fn save_article(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashArticleId,
    name: &str,
    direction: CashDirection,
    parent_id: Option<CashArticleId>,
    is_group: bool,
) -> Result<(), AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    lock_catalog(ctx, tx).await?;
    let name = catalog_name(ctx, name)?;
    athletica_core::ensure!(
        parent_id != Some(id) && !(is_group && parent_id.is_some()),
        ledger_error(ctx, "CASH_ARTICLE_DEPTH")
    );
    if let Some(parent_id) = parent_id {
        let parent = article_by_id(ctx, tx, parent_id).await?;
        athletica_core::ensure!(
            parent.is_group
                && parent.parent_id.is_none()
                && !parent.archived
                && parent.system_code.is_none()
                && parent.direction == direction,
            ledger_error(ctx, "CASH_ARTICLE_PARENT_INVALID")
        );
    }
    let exists: Option<CashArticleId> =
        sqlx::query_scalar("SELECT id FROM cash_articles WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *tx)
            .await?;
    let direction_code = db_code(direction).to_lowercase();
    if exists.is_some() {
        let old = article_by_id(ctx, tx, id).await?;
        athletica_core::ensure!(
            old.system_code.is_none(),
            ledger_error(ctx, "CASH_ARTICLE_SYSTEM_IMMUTABLE")
        );
        let child: Option<CashArticleId> = sqlx::query_scalar(
            "SELECT id FROM cash_articles WHERE org_id = $1 AND parent_id = $2 LIMIT 1",
        )
        .bind(ctx.org_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        athletica_core::ensure!(
            child.is_none() || (is_group && parent_id.is_none() && direction == old.direction),
            ledger_error(ctx, "CASH_ARTICLE_HAS_CHILDREN")
        );
        if direction != old.direction || is_group != old.is_group {
            athletica_core::ensure!(
                !has_movements(ctx, tx, id).await?,
                ledger_error(ctx, "CASH_ARTICLE_HAS_MOVEMENTS")
            );
        }
        sqlx::query(
            "UPDATE cash_articles SET name = $1, direction = $2, parent_id = $3, is_group = $4
             WHERE id = $5 AND org_id = $6",
        )
        .bind(name)
        .bind(&direction_code)
        .bind(parent_id)
        .bind(is_group)
        .bind(id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .on_violation("uq_cash_articles_name", || article_name_taken(ctx))?;
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO cash_articles (id, org_id, name, direction, parent_id, is_group)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(name)
    .bind(&direction_code)
    .bind(parent_id)
    .bind(is_group)
    .execute(&mut *tx)
    .await
    .on_violation("uq_cash_articles_name", || article_name_taken(ctx))
    .on_violation("cash_articles_pkey", || {
        ledger_error(ctx, "CASH_ARTICLE_NOT_FOUND")
    })?;
    Ok(())
}

/// Переводит статью [id] в архив или возвращает из него по флагу [archived] (`CashArticles.archive`); нужно право
/// `CAN_MANAGE_FINANCE`. Системная статья не архивируется, группа с действующими статьями — тоже; статья
/// архивной группы из архива не возвращается.
pub async fn archive_article(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashArticleId,
    archived: bool,
) -> Result<(), AppError> {
    require(ctx, UserPermission::CanManageFinance)?;
    lock_catalog(ctx, tx).await?;
    let article = article_by_id(ctx, tx, id).await?;
    athletica_core::ensure!(
        article.system_code.is_none(),
        ledger_error(ctx, "CASH_ARTICLE_SYSTEM_IMMUTABLE")
    );
    if archived {
        let active_child: Option<CashArticleId> = sqlx::query_scalar(
            "SELECT id FROM cash_articles WHERE org_id = $1 AND parent_id = $2 AND NOT archived LIMIT 1",
        )
        .bind(ctx.org_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        athletica_core::ensure!(
            active_child.is_none(),
            ledger_error(ctx, "CASH_ARTICLE_ACTIVE_CHILDREN")
        );
    } else if let Some(parent_id) = article.parent_id {
        athletica_core::ensure!(
            !article_by_id(ctx, tx, parent_id).await?.archived,
            ledger_error(ctx, "CASH_ARTICLE_PARENT_INVALID")
        );
    }
    sqlx::query("UPDATE cash_articles SET archived = $1 WHERE id = $2 AND org_id = $3")
        .bind(archived)
        .bind(id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .on_violation("uq_cash_articles_name", || article_name_taken(ctx))?;
    Ok(())
}

/// Были ли движения по статье [id]: каждая операция по несистемной статье заводит её счёт прихода или расхода в
/// главной книге, поэтому наличия счёта достаточно.
async fn has_movements(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: CashArticleId,
) -> Result<bool, AppError> {
    let account: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM ledger_accounts WHERE org_id = $1 AND article_id = $2 LIMIT 1",
    )
    .bind(ctx.org_id)
    .bind(id)
    .fetch_optional(tx)
    .await?;
    Ok(account.is_some())
}

/// Блокирует организацию, сериализуя изменения дерева статей: архив группы не гоняется с созданием дочерней.
async fn lock_catalog(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    sqlx::query("SELECT id FROM organizations WHERE id = $1 FOR UPDATE")
        .bind(ctx.org_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// Ошибка занятого названия статьи.
fn article_name_taken(ctx: &EmployeeCtx) -> AppError {
    AppError::domain(
        "CASH_ARTICLE_NAME_TAKEN",
        CASH_ARTICLE_NAME_TAKEN.get(ctx.lang),
    )
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::BranchAccess;
    use athletica_core::money::Currency;
    use jiff::civil::date;

    use super::*;
    use crate::cash_operations::{self, CashOperation};
    use crate::testing::FinanceFixture;

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Касса [name] без филиала и остатка.
    fn account(id: CashAccountId, name: &str) -> SaveCashAccount {
        SaveCashAccount {
            id,
            name: name.into(),
            kind: CashAccountKind::Cash,
            branch_id: None,
            opening_balance: None,
            opening_on: None,
        }
    }

    async fn save_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        input: SaveCashAccount,
    ) -> Result<(), AppError> {
        let ledger = FinanceFixture::ledger().unwrap();
        p.attempt(async |tx| save(ctx, tx, &ledger, &input).await)
            .await
            .unwrap()
    }

    async fn archive_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        id: CashAccountId,
        archived: bool,
    ) -> Result<(), AppError> {
        p.attempt(async |tx| archive(ctx, tx, id, archived).await)
            .await
            .unwrap()
    }

    async fn save_article_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        id: CashArticleId,
        name: &str,
        direction: CashDirection,
        parent: Option<CashArticleId>,
        is_group: bool,
    ) -> Result<(), AppError> {
        p.attempt(async |tx| save_article(ctx, tx, id, name, direction, parent, is_group).await)
            .await
            .unwrap()
    }

    async fn archive_article_as(
        p: &FinanceFixture,
        ctx: &EmployeeCtx,
        id: CashArticleId,
        archived: bool,
    ) -> Result<(), AppError> {
        p.attempt(async |tx| archive_article(ctx, tx, id, archived).await)
            .await
            .unwrap()
    }

    /// Остаток кассы [id] и дата её начального остатка.
    async fn opening(p: &FinanceFixture, id: CashAccountId) -> (Money, Option<Date>) {
        let (total, day): (rust_decimal::Decimal, Option<jiff_sqlx::Date>) = sqlx::query_as(
            "SELECT COALESCE(SUM(p.amount), 0), MIN(t.occurred_on) FROM ledger_postings p
             JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'cash'
             JOIN ledger_transactions t ON t.id = p.transaction_id AND t.kind = 'opening'
             WHERE a.cash_account_id = $1",
        )
        .bind(id)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        (
            Money::from_db(total, Currency::Rub).unwrap(),
            day.map(|it| it.to_jiff()),
        )
    }

    /// Строка кассы: название, вид, филиал, архив.
    async fn stored(
        p: &FinanceFixture,
        id: CashAccountId,
    ) -> Option<(String, String, Option<BranchId>, bool)> {
        sqlx::query_as("SELECT name, kind, branch_id, archived FROM cash_accounts WHERE id = $1")
            .bind(id)
            .fetch_optional(&p.f.db.pool)
            .await
            .unwrap()
    }

    /// «касса с остатком архив восстановление и занятое имя» (`FinanceTest`): остаток записан книгой датой
    /// остатка, занятое название, архив и возврат из архива; название обрезается, переименование не трогает остаток.
    #[tokio::test]
    async fn cash_account_opening_archive_and_name_taken() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let safe = CashAccountId::generate();
        save_as(
            &p,
            ctx,
            SaveCashAccount {
                name: "  Safe ".into(),
                branch_id: Some(p.f.branch_id),
                opening_balance: Some(rub(15_000)),
                opening_on: Some(date(2026, 10, 1)),
                ..account(safe, "")
            },
        )
        .await
        .unwrap();
        assert_eq!(
            opening(&p, safe).await,
            (rub(15_000), Some(date(2026, 10, 1)))
        );
        assert_eq!(
            stored(&p, safe).await,
            Some(("Safe".into(), "cash".into(), Some(p.f.branch_id), false))
        );
        let taken = save_as(&p, ctx, account(CashAccountId::generate(), "SAFE"))
            .await
            .unwrap_err();
        assert_eq!(taken.code(), "CASH_ACCOUNT_NAME_TAKEN");
        archive_as(&p, ctx, safe, true).await.unwrap();
        let archived = p
            .attempt(async |tx| ensure_active(ctx, tx, safe).await)
            .await
            .unwrap()
            .unwrap_err();
        assert_eq!(archived.code(), "CASH_ACCOUNT_ARCHIVED");
        let twin = CashAccountId::generate();
        save_as(&p, ctx, account(twin, "Safe")).await.unwrap();
        let restore = archive_as(&p, ctx, safe, false).await.unwrap_err();
        assert_eq!(restore.code(), "CASH_ACCOUNT_NAME_TAKEN");
        archive_as(&p, ctx, twin, true).await.unwrap();
        archive_as(&p, ctx, safe, false).await.unwrap();
        assert!(!stored(&p, safe).await.unwrap().3);
        save_as(
            &p,
            ctx,
            SaveCashAccount {
                kind: CashAccountKind::Bank,
                ..account(safe, "Bank safe")
            },
        )
        .await
        .unwrap();
        assert_eq!(
            stored(&p, safe).await,
            Some(("Bank safe".into(), "bank".into(), None, false))
        );
        assert_eq!(opening(&p, safe).await.0, rub(15_000));
    }

    /// Проверки ввода кассы в порядке Kotlin: право, название, филиал, остаток только при создании, валюта, дата.
    #[tokio::test]
    async fn cash_account_validation() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let mut viewer = ctx.clone();
        viewer.employee.is_owner = false;
        viewer
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanViewFinance);
        let id = CashAccountId::generate();
        let foreign_branch = BranchId::generate();
        let cases = [
            (&viewer, account(id, "Safe"), "PERMISSION_DENIED"),
            (ctx, account(id, " \u{3000} "), "FINANCE_NAME_REQUIRED"),
            (ctx, account(id, &"x".repeat(256)), "FINANCE_NAME_REQUIRED"),
            (
                ctx,
                SaveCashAccount {
                    branch_id: Some(foreign_branch),
                    ..account(id, "Safe")
                },
                "BRANCH_NOT_FOUND",
            ),
            (
                ctx,
                SaveCashAccount {
                    opening_balance: Some(Money::new(100, Currency::Usd)),
                    ..account(id, "Safe")
                },
                "LEDGER_CURRENCY_MISMATCH",
            ),
            (
                ctx,
                SaveCashAccount {
                    opening_on: Some(date(2026, 10, 17)),
                    ..account(id, "Safe")
                },
                "FINANCE_FUTURE_DATE",
            ),
            (
                ctx,
                SaveCashAccount {
                    opening_balance: Some(rub(100)),
                    ..account(p.cash, "Cash")
                },
                "CASH_OPENING_ONLY_ON_CREATE",
            ),
        ];
        for (ctx, input, code) in cases {
            let name = input.name.clone();
            assert_eq!(
                save_as(&p, ctx, input).await.unwrap_err().code(),
                code,
                "{name}"
            );
        }
        assert!(stored(&p, id).await.is_none());
        save_as(&p, ctx, account(id, &"я".repeat(255)))
            .await
            .unwrap();
        save_as(
            &p,
            ctx,
            SaveCashAccount {
                opening_balance: Some(rub(0)),
                ..account(CashAccountId::generate(), "Zero")
            },
        )
        .await
        .unwrap();
        let entries: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM ledger_transactions WHERE org_id = $1 AND kind = 'opening'",
        )
        .bind(ctx.org_id)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        assert_eq!(entries, 0);
    }

    /// Касса чужой организации и недоступного филиала: ни создать, ни изменить, ни архивировать — и строка не
    /// меняется.
    #[tokio::test]
    async fn cash_account_of_other_org_or_branch_is_untouchable() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign = p.cash_account(other.org_id, None).await.unwrap();
        let before = stored(&p, foreign).await;
        let saved = save_as(&p, ctx, account(foreign, "Mine"))
            .await
            .unwrap_err();
        assert_eq!(saved.code(), "CASH_ACCOUNT_NOT_FOUND");
        let archived = archive_as(&p, ctx, foreign, true).await.unwrap_err();
        assert_eq!(archived.code(), "CASH_ACCOUNT_NOT_FOUND");
        let branch = save_as(
            &p,
            ctx,
            SaveCashAccount {
                branch_id: Some(other.branch_id),
                ..account(CashAccountId::generate(), "Other")
            },
        )
        .await
        .unwrap_err();
        assert_eq!(branch.code(), "BRANCH_NOT_FOUND");
        assert_eq!(stored(&p, foreign).await, before);

        let north = BranchId::generate();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'North')")
            .bind(north)
            .bind(ctx.org_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        let north_cash = p.cash_account(ctx.org_id, Some(north)).await.unwrap();
        let mut restricted = ctx.clone();
        restricted.employee.is_owner = false;
        restricted
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanManageFinance);
        restricted.employee.available_branches = BranchAccess::Selected(vec![p.f.branch_id]);
        let cases = [
            save_as(&p, &restricted, account(north_cash, "Mine")).await,
            archive_as(&p, &restricted, north_cash, true).await,
            save_as(
                &p,
                &restricted,
                SaveCashAccount {
                    branch_id: Some(north),
                    ..account(CashAccountId::generate(), "North 2")
                },
            )
            .await,
            save_as(
                &p,
                &restricted,
                SaveCashAccount {
                    branch_id: Some(north),
                    ..account(p.cash, "Cash")
                },
            )
            .await,
        ];
        for result in cases {
            assert_eq!(result.unwrap_err().code(), "CASH_ACCOUNT_ACCESS_DENIED");
        }
        assert!(!stored(&p, north_cash).await.unwrap().3);
    }

    /// «статьи два уровня архив и системные статьи» (`FinanceTest`).
    #[tokio::test]
    async fn articles_two_levels_archive_and_system() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let group = CashArticleId::generate();
        let child = CashArticleId::generate();
        let expense = CashDirection::Expense;
        save_article_as(&p, ctx, group, "Space", expense, None, true)
            .await
            .unwrap();
        save_article_as(&p, ctx, child, "Rent", expense, Some(group), false)
            .await
            .unwrap();
        let third = CashArticleId::generate();
        let cases = [
            (
                save_article_as(&p, ctx, third, "Third", expense, Some(child), false).await,
                "CASH_ARTICLE_PARENT_INVALID",
            ),
            (
                save_article_as(&p, ctx, third, "Sub", expense, Some(group), true).await,
                "CASH_ARTICLE_DEPTH",
            ),
            (
                save_article_as(&p, ctx, third, "Self", expense, Some(third), false).await,
                "CASH_ARTICLE_DEPTH",
            ),
            (
                save_article_as(
                    &p,
                    ctx,
                    third,
                    "Income",
                    CashDirection::Income,
                    Some(group),
                    false,
                )
                .await,
                "CASH_ARTICLE_PARENT_INVALID",
            ),
            (
                save_article_as(&p, ctx, third, "rent", expense, Some(group), false).await,
                "CASH_ARTICLE_NAME_TAKEN",
            ),
            (
                save_article_as(&p, ctx, group, "Space", expense, None, false).await,
                "CASH_ARTICLE_HAS_CHILDREN",
            ),
            (
                archive_article_as(&p, ctx, group, true).await,
                "CASH_ARTICLE_ACTIVE_CHILDREN",
            ),
        ];
        for (result, code) in cases {
            assert_eq!(result.unwrap_err().code(), code);
        }
        let system = p
            .attempt(async |tx| system_article(ctx, tx, "client_receipts").await)
            .await
            .unwrap()
            .unwrap();
        let changed = save_article_as(
            &p,
            ctx,
            system,
            "Changed",
            CashDirection::Income,
            None,
            false,
        )
        .await;
        assert_eq!(changed.unwrap_err().code(), "CASH_ARTICLE_SYSTEM_IMMUTABLE");
        let archived = archive_article_as(&p, ctx, system, true).await;
        assert_eq!(
            archived.unwrap_err().code(),
            "CASH_ARTICLE_SYSTEM_IMMUTABLE"
        );
        archive_article_as(&p, ctx, child, true).await.unwrap();
        archive_article_as(&p, ctx, group, true).await.unwrap();
        let restore = archive_article_as(&p, ctx, child, false).await;
        assert_eq!(restore.unwrap_err().code(), "CASH_ARTICLE_PARENT_INVALID");
        archive_article_as(&p, ctx, group, false).await.unwrap();
        archive_article_as(&p, ctx, child, false).await.unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cash_articles WHERE org_id = $1")
            .bind(ctx.org_id)
            .fetch_one(&p.f.db.pool)
            .await
            .unwrap();
        assert_eq!(count, 6);
    }

    /// «направление и признак группы статьи с движениями не меняются» (`FinanceTest`).
    #[tokio::test]
    async fn article_with_movements_keeps_direction_and_kind() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let article = CashArticleId::generate();
        let (expense, income) = (CashDirection::Expense, CashDirection::Income);
        save_article_as(&p, ctx, article, "Rent 2", expense, None, false)
            .await
            .unwrap();
        save_article_as(&p, ctx, article, "Rent 2", income, None, false)
            .await
            .unwrap();
        save_article_as(&p, ctx, article, "Rent 2", expense, None, false)
            .await
            .unwrap();
        let ledger = FinanceFixture::ledger().unwrap();
        let operation = CashOperation {
            cash_account_id: p.cash,
            article_id: article,
            amount: rub(100),
            occurred_on: FinanceFixture::today(),
            counterparty_employee_id: None,
            counterparty_text: None,
            comment: None,
        };
        p.attempt(async |tx| cash_operations::record(ctx, tx, &ledger, operation, expense).await)
            .await
            .unwrap()
            .unwrap();
        let direction = save_article_as(&p, ctx, article, "Rent 2", income, None, false).await;
        assert_eq!(direction.unwrap_err().code(), "CASH_ARTICLE_HAS_MOVEMENTS");
        let group = save_article_as(&p, ctx, article, "Rent 2", expense, None, true).await;
        assert_eq!(group.unwrap_err().code(), "CASH_ARTICLE_HAS_MOVEMENTS");
        save_article_as(&p, ctx, article, "Office rent", expense, None, false)
            .await
            .unwrap();
    }

    /// Статья чужой организации: ни изменить, ни архивировать, ни выбрать группой; без права — отказ.
    #[tokio::test]
    async fn article_of_other_org_is_untouchable() {
        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let (other, _) = p.f.other_org().await.unwrap();
        let foreign_group: CashArticleId = sqlx::query_scalar(
            "INSERT INTO cash_articles (org_id, name, direction, is_group) VALUES ($1, 'Group', 'expense', true)
             RETURNING id",
        )
        .bind(other.org_id)
        .fetch_one(&p.f.db.pool)
        .await
        .unwrap();
        let expense = CashDirection::Expense;
        let saved = save_article_as(&p, ctx, foreign_group, "Mine", expense, None, true).await;
        assert_eq!(saved.unwrap_err().code(), "CASH_ARTICLE_NOT_FOUND");
        let archived = archive_article_as(&p, ctx, foreign_group, true).await;
        assert_eq!(archived.unwrap_err().code(), "CASH_ARTICLE_NOT_FOUND");
        let child = CashArticleId::generate();
        let parent =
            save_article_as(&p, ctx, child, "Child", expense, Some(foreign_group), false).await;
        assert_eq!(parent.unwrap_err().code(), "CASH_ARTICLE_NOT_FOUND");
        let name: String = sqlx::query_scalar("SELECT name FROM cash_articles WHERE id = $1")
            .bind(foreign_group)
            .fetch_one(&p.f.db.pool)
            .await
            .unwrap();
        assert_eq!(name, "Group");
        let mut cashier = ctx.clone();
        cashier.employee.is_owner = false;
        cashier
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanAcceptPayments);
        let denied = save_article_as(&p, &cashier, child, "Child", expense, None, false).await;
        assert_eq!(denied.unwrap_err().code(), "PERMISSION_DENIED");
        let denied = archive_article_as(&p, &cashier, p.rent, true).await;
        assert_eq!(denied.unwrap_err().code(), "PERMISSION_DENIED");
    }
}
