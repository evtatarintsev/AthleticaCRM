//! Проекции финансов — аналог `read/finance`: лицевой счёт клиента, кассовый журнал, ДДС; общие фрагменты SQL
//! (`FinanceSql.kt`) — здесь, их же использует карточка продажи [`crate::sales`].
//!
//! Фрагменты ссылаются на параметры запроса по общему соглашению: `$2` — организация, `$3` — код валюты,
//! `$4` — сотрудник. Ответ собирает один SQL в JSON модели, как в Kotlin.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::permissions::UserPermission;
use i18n::finance::FINANCE_ACCESS_DENIED;
use serde::de::DeserializeOwned;

pub mod cash_flow;
pub mod journal;
pub mod ledger;

/// Денежное выражение SQL [expression] как JSON-объект `Money` (`moneyJsonSql`); валюта — параметр `$3`. Все
/// поддерживаемые валюты имеют два разряда; выражения задаются только кодом проекций, не вводом пользователя.
pub(crate) fn money_json(expression: &str) -> String {
    format!("jsonb_build_object('minorUnits', (({expression}) * 100)::bigint, 'currency', $3)")
}

/// Условие «транзакция [alias] записана сегодня» в поясе организации `$2`; сегодня — параметр [today]
/// (`createdTodaySql`).
pub(crate) fn created_today(alias: &str, today: &str) -> String {
    format!(
        "({alias}.created_at AT TIME ZONE (SELECT timezone FROM organizations WHERE id = $2))::date = {today}"
    )
}

/// Касса `c` доступна сотруднику организации (`CASH_ACCESS_SQL`): общая или филиала, к которому есть доступ, включая
/// владельца; [org] и [employee] — номера параметров запроса (`"$2"`), а не значения.
pub(crate) fn cash_access(org: &str, employee: &str) -> String {
    format!(
        "(c.branch_id IS NULL OR EXISTS (
    SELECT 1 FROM employees access_employee WHERE access_employee.id = {employee} AND access_employee.org_id = {org} AND
    (access_employee.is_owner OR access_employee.all_branches_access OR EXISTS (
        SELECT 1 FROM employee_branches eb WHERE eb.employee_id = access_employee.id AND eb.branch_id = c.branch_id
    ))
))"
    )
}

/// Возврат закрывает возможность исправить одну оплату `t` отдельно от продажи (`SALE_HAS_RETURN_SQL`).
pub(crate) const SALE_HAS_RETURN_SQL: &str = "EXISTS (
    SELECT 1 FROM ledger_transactions returned WHERE returned.sale_id = t.sale_id
    AND returned.org_id = t.org_id AND returned.kind = 'sale_return'
    AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = returned.id)
)";

/// Все кассы операции `t` доступны сотруднику (`TRANSACTION_CASH_ACCESS_SQL`).
pub(crate) fn transaction_cash_access() -> String {
    let access = cash_access("$2", "$4");
    format!(
        "NOT EXISTS (
    SELECT 1 FROM ledger_postings cash_p JOIN ledger_accounts cash_a ON cash_a.id = cash_p.account_id AND cash_a.kind = 'cash' AND cash_a.org_id = $2
    JOIN cash_accounts c ON c.id = cash_a.cash_account_id AND c.org_id = $2
    WHERE cash_p.transaction_id = t.id AND NOT {access}
)"
    )
}

/// Проверяет у сотрудника финансовое право [permission] (`requireFinancePermission`).
fn require(ctx: &EmployeeCtx, permission: UserPermission) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(permission),
        "PERMISSION_DENIED",
        FINANCE_ACCESS_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Модель ответа из JSON [response], собранного SQL проекции [what].
fn decode<T: DeserializeOwned>(what: &str, response: &str) -> Result<T, AppError> {
    serde_json::from_str(response)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("{what}: {err}")))
}
