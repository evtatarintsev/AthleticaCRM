//! Таблица показателей раздела «Отчёты» — аналог `reportsTable` из `ReportsRoutes.kt` и `ReportPeriods`.
//!
//! Строки дают источники-сводки отчётов (`ReportTableSource`); в Kotlin их список пока пуст, поэтому таблица —
//! только период и прошлый период.

use api::generated::models::{ReportFilter, ReportsTableResponse};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::period::DateRange;
use athletica_core::permissions::UserPermission;
use i18n::reports::REPORTS_ACCESS_DENIED;
use jiff::ToSpan;
use jiff::civil::Date;

/// Наибольшая длина периода отчёта в днях (`ReportPeriod.MAX_DAYS`).
const MAX_DAYS: i32 = 366;

/// Период отчёта и прошлый период, с которым он сравнивается (`ReportPeriods`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPeriods {
    /// Даты периода включительно.
    pub period: DateRange,
    /// Даты прошлого периода включительно — те же числа месяцем раньше.
    pub base_period: DateRange,
}

/// Ошибка периода с сообщением [message]; Kotlin отвечает по-русски при любом языке.
fn invalid(message: impl Into<String>) -> AppError {
    AppError::domain("REPORT_PERIOD_INVALID", message)
}

/// Период из дат [filter] при сегодняшней дате [today] организации и прошлый период (`ReportPeriods.of`): обе
/// даты заданы, начало не позже конца, конец не в будущем, период короче [`MAX_DAYS`] дней.
pub fn periods(filter: &ReportFilter, today: Date) -> Result<ReportPeriods, AppError> {
    let from = athletica_core::ensure_some!(filter.from, invalid("Укажите начало периода")).0;
    let to = athletica_core::ensure_some!(filter.to, invalid("Укажите конец периода")).0;
    athletica_core::ensure!(from <= to, invalid("Начало периода позже его конца"));
    athletica_core::ensure!(to <= today, invalid("Период не может заходить в будущее"));
    let days = from
        .until(to)
        .map_err(|err| AppError::Internal(err.into()))?
        .get_days();
    athletica_core::ensure!(
        days < MAX_DAYS,
        invalid(format!("Период не может быть длиннее {MAX_DAYS} дней"))
    );
    Ok(ReportPeriods {
        period: DateRange { from, to },
        base_period: DateRange {
            from: month_before(from)?,
            to: month_before(to)?,
        },
    })
}

/// То же число месяцем раньше: последний день месяца — последний день прошлого месяца, число, которого в прошлом
/// месяце нет, — тоже его последний день.
fn month_before(date: Date) -> Result<Date, AppError> {
    let result = if date == date.last_of_month() {
        date.first_of_month().yesterday()
    } else {
        date.checked_sub(1.month())
    };
    result.map_err(|err| AppError::Internal(err.into()))
}

/// Таблица показателей по фильтру [filter] при сегодняшней дате [today] организации: нужно право
/// `CAN_VIEW_REPORTS`, филиал фильтра — из доступных сотруднику.
pub fn table(
    ctx: &EmployeeCtx,
    filter: &ReportFilter,
    today: Date,
) -> Result<ReportsTableResponse, AppError> {
    let denied = || AppError::domain("PERMISSION_DENIED", REPORTS_ACCESS_DENIED.get(ctx.lang));
    athletica_core::ensure!(ctx.has_permission(UserPermission::CanViewReports), denied());
    if let Some(branch_id) = filter.branch_id {
        athletica_core::ensure!(ctx.employee.has_access_to(branch_id), denied());
    }
    let periods = periods(filter, today)?;
    // shortcut: источников строк в Kotlin нет (`reportTableSources` пуст); отчёт со сводкой добавит их здесь с
    // отбором по своим правам сверх `CAN_VIEW_REPORTS`.
    Ok(ReportsTableResponse {
        period: periods.period,
        base_period: periods.base_period,
        rows: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::BranchAccess;
    use athletica_core::ids::{BranchId, OrgId};
    use athletica_core::testing::employee_ctx;
    use athletica_core::time::LocalDate;
    use jiff::civil::date;

    use super::*;

    const TODAY: Date = date(2026, 11, 27);

    fn filter(from: Option<Date>, to: Option<Date>) -> ReportFilter {
        ReportFilter {
            from: from.map(LocalDate),
            to: to.map(LocalDate),
            branch_id: None,
        }
    }

    fn range(from: Date, to: Date) -> DateRange {
        DateRange { from, to }
    }

    /// Прошлый период для периода [from] … [to].
    fn base(from: Date, to: Date) -> DateRange {
        periods(&filter(Some(from), Some(to)), TODAY)
            .unwrap()
            .base_period
    }

    /// Примеры `ReportPeriodsTest`.
    #[test]
    fn periods_like_kotlin() {
        let period = |from, to| {
            periods(&filter(Some(from), Some(to)), TODAY)
                .unwrap()
                .period
        };
        assert_eq!(
            period(date(2026, 10, 11), date(2026, 10, 20)),
            range(date(2026, 10, 11), date(2026, 10, 20))
        );
        assert_eq!(
            period(date(2026, 11, 5), date(2026, 11, 5)),
            range(date(2026, 11, 5), date(2026, 11, 5))
        );
        let cases = [
            ((2026, 10, 11), (2026, 10, 20), (2026, 9, 11), (2026, 9, 20)),
            ((2026, 9, 1), (2026, 9, 30), (2026, 8, 1), (2026, 8, 31)),
            ((2026, 3, 1), (2026, 3, 31), (2026, 2, 1), (2026, 2, 28)),
            ((2024, 3, 1), (2024, 3, 31), (2024, 2, 1), (2024, 2, 29)),
            ((2026, 3, 1), (2026, 3, 30), (2026, 2, 1), (2026, 2, 28)),
            ((2024, 3, 1), (2024, 3, 30), (2024, 2, 1), (2024, 2, 29)),
            ((2026, 9, 30), (2026, 9, 30), (2026, 8, 31), (2026, 8, 31)),
            ((2026, 1, 1), (2026, 1, 10), (2025, 12, 1), (2025, 12, 10)),
            ((2026, 1, 1), (2026, 6, 30), (2025, 12, 1), (2026, 5, 31)),
        ];
        let d = |(y, m, d): (i16, i8, i8)| date(y, m, d);
        for (from, to, base_from, base_to) in cases {
            assert_eq!(
                base(d(from), d(to)),
                range(d(base_from), d(base_to)),
                "{from:?}…{to:?}"
            );
        }
    }

    #[test]
    fn invalid_period_is_rejected() {
        let cases = [
            filter(None, Some(TODAY)),
            filter(Some(TODAY), None),
            filter(Some(date(2026, 11, 20)), Some(date(2026, 11, 10))),
            filter(Some(date(2026, 11, 20)), Some(date(2026, 11, 28))),
            filter(Some(date(2025, 11, 26)), Some(TODAY)),
        ];
        for case in cases {
            let error = periods(&case, TODAY).unwrap_err();
            assert_eq!(error.code(), "REPORT_PERIOD_INVALID", "{case:?}");
        }
        assert_eq!(
            periods(&filter(Some(date(2025, 11, 27)), Some(TODAY)), TODAY)
                .unwrap()
                .period,
            range(date(2025, 11, 27), TODAY)
        );
    }

    /// «фильтр читается из JSON» (`ReportPeriodsTest`): даты — строками, пустой объект — фильтр без дат.
    #[test]
    fn filter_from_json() {
        let november: ReportFilter =
            serde_json::from_str(r#"{"from":"2026-11-01","to":"2026-11-05"}"#).unwrap();
        assert_eq!(
            november,
            filter(Some(date(2026, 11, 1)), Some(date(2026, 11, 5)))
        );
        let empty: ReportFilter = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, ReportFilter::default());
    }

    /// Примеры `ReportsRoutesTest`: право на отчёты, филиал, период; права проверяются раньше периода.
    #[test]
    fn table_needs_reports_permission_and_branch_access() {
        let mut ctx = employee_ctx(OrgId::generate());
        let november = filter(Some(date(2026, 11, 1)), Some(TODAY));
        assert_eq!(
            table(&ctx, &ReportFilter::default(), TODAY)
                .unwrap_err()
                .code(),
            "PERMISSION_DENIED"
        );
        ctx.employee
            .permissions
            .granted
            .insert(UserPermission::CanViewReports);
        let response = table(&ctx, &november, TODAY).unwrap();
        assert!(response.rows.is_empty());
        assert_eq!(response.period.from, date(2026, 11, 1));
        assert_eq!(response.base_period.to, date(2026, 10, 27));
        assert_eq!(
            table(&ctx, &ReportFilter::default(), TODAY)
                .unwrap_err()
                .code(),
            "REPORT_PERIOD_INVALID"
        );
        ctx.employee.available_branches = BranchAccess::Selected(vec![ctx.branch_id]);
        let foreign = ReportFilter {
            branch_id: Some(BranchId::generate()),
            ..november.clone()
        };
        assert_eq!(
            table(&ctx, &foreign, TODAY).unwrap_err().code(),
            "PERMISSION_DENIED"
        );
        let own = ReportFilter {
            branch_id: Some(ctx.branch_id),
            ..november
        };
        assert!(table(&ctx, &own, TODAY).is_ok());
    }
}
