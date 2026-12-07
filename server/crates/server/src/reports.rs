//! Раздел «Отчёты» — реализация `ReportsApi` (аналог `routes/ReportsRoutes.kt`): таблица показателей
//! `read::reports::table` при «сегодня» организации по `Clock` и её выгрузка в CSV или Excel.

use std::sync::Arc;

use api::generated::models::{
    ReportFilter, ReportValue, ReportsTableExportRequest, ReportsTableResponse,
};
use api::generated::reports::{ReportsApi, reports_routes};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::lang::Lang;
use axum::Router;
use i18n::reports::REPORTS_COLUMNS;

use crate::export::{ExportCell, ExportTable, export_file_as};
use crate::state::AppState;

/// Маршруты отчётов над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    reports_routes(state.clone(), state.clone())
}

impl AppState {
    /// Таблица показателей по фильтру [filter] на «сегодня» организации.
    async fn reports_table(
        &self,
        ctx: &EmployeeCtx,
        filter: &ReportFilter,
    ) -> Result<ReportsTableResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let today = domain::org::today(ctx, &mut conn, self.clock.now()).await?;
        read::reports::table(ctx, filter, today)
    }
}

impl ReportsApi for AppState {
    async fn table(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ReportFilter,
    ) -> Result<ReportsTableResponse, AppError> {
        self.reports_table(&ctx, &body).await
    }

    async fn table_export(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        body: ReportsTableExportRequest,
    ) -> Result<Vec<u8>, AppError> {
        let table = self.reports_table(&ctx, &body.filter).await?;
        let filename = format!("reports-{}-{}", table.period.from, table.period.to);
        export_file_as(
            call,
            &filename,
            body.format,
            &export_table(&table, ctx.lang),
        )
    }
}

/// Таблица выгрузки на языке [lang]: «Показатель», «Период», «Прошлый период», «Изменение».
fn export_table(table: &ReportsTableResponse, lang: Lang) -> ExportTable {
    ExportTable {
        headers: REPORTS_COLUMNS.map(|it| it.get(lang).to_owned()).to_vec(),
        rows: table
            .rows
            .iter()
            .map(|row| {
                vec![
                    ExportCell::Text(row.label.clone()),
                    cell(&row.value),
                    row.base.as_ref().map_or(ExportCell::Empty, cell),
                    change(&row.value, row.base.as_ref())
                        .map_or(ExportCell::Empty, ExportCell::Percent),
                ]
            })
            .collect(),
    }
}

/// Ячейка выгрузки значения показателя.
fn cell(value: &ReportValue) -> ExportCell {
    match value {
        ReportValue::Amount(it) => ExportCell::Amount(it.amount),
        ReportValue::Count(it) => ExportCell::Number(it.count),
        ReportValue::Percent(it) => ExportCell::Percent(it.share),
    }
}

/// Изменение показателя [value] к прошлому периоду [base] (`reportChange`): у сумм и количеств — относительное к
/// модулю прошлого значения, у долей — разность; сравнивать не с чем (нет прошлого, ноль, разные виды) — `None`.
fn change(value: &ReportValue, base: Option<&ReportValue>) -> Option<f64> {
    match (value, base?) {
        (ReportValue::Amount(value), ReportValue::Amount(base)) if base.amount.minor_units != 0 => {
            Some(
                (value.amount.minor_units - base.amount.minor_units) as f64
                    / base.amount.minor_units.abs() as f64,
            )
        }
        (ReportValue::Count(value), ReportValue::Count(base)) if base.count != 0 => {
            Some((value.count - base.count) as f64 / base.count.abs() as f64)
        }
        (ReportValue::Percent(value), ReportValue::Percent(base)) => Some(value.share - base.share),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use api::generated::models::{
        ExportFormat, ReportBetter, ReportValueAmount, ReportValueCount, ReportValuePercent,
        ReportsTableRow,
    };
    use athletica_core::money::{Currency, Money};
    use athletica_core::period::DateRange;
    use athletica_core::permissions::UserPermission;
    use athletica_core::time::LocalDate;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode, header};
    use domain::testing::MembershipFixture;
    use jiff::civil::date;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `ReportsApi` по спеке.
    const OPERATIONS: [&str; 2] = ["/api/reports/table", "/api/reports/table/export"];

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

    fn amount(minor: i64) -> ReportValue {
        ReportValue::Amount(ReportValueAmount {
            amount: Money::new(minor, Currency::Rub),
        })
    }

    fn count(count: i64) -> ReportValue {
        ReportValue::Count(ReportValueCount { count })
    }

    fn percent(share: f64) -> ReportValue {
        ReportValue::Percent(ReportValuePercent { share })
    }

    /// Примеры `ReportChangeTest`.
    #[test]
    fn change_like_kotlin() {
        assert_eq!(change(&amount(150), Some(&amount(100))), Some(0.5));
        assert_eq!(change(&amount(50), Some(&amount(-100))), Some(1.5));
        assert_eq!(change(&amount(-200), Some(&amount(-100))), Some(-1.0));
        assert_eq!(change(&count(3), Some(&count(4))), Some(-0.25));
        assert_eq!(change(&percent(0.75), Some(&percent(0.5))), Some(0.25));
        assert_eq!(change(&amount(100), None), None);
        assert_eq!(change(&amount(100), Some(&amount(0))), None);
        assert_eq!(change(&count(1), Some(&amount(100))), None);
    }

    fn response(rows: Vec<ReportsTableRow>) -> ReportsTableResponse {
        ReportsTableResponse {
            period: DateRange {
                from: date(2026, 1, 1),
                to: date(2026, 2, 28),
            },
            base_period: DateRange {
                from: date(2025, 12, 1),
                to: date(2026, 1, 31),
            },
            rows,
        }
    }

    fn row(label: &str, value: ReportValue, base: Option<ReportValue>) -> ReportsTableRow {
        ReportsTableRow {
            report_id: label.into(),
            label: label.into(),
            value,
            base,
            better: ReportBetter::Up,
        }
    }

    /// Строки показателей: сумма числом, количество целым, доля долей; изменение к прошлому периоду — доля.
    #[test]
    fn export_rows_and_csv() {
        let table = export_table(
            &response(vec![
                row("Выручка", amount(150_000), Some(amount(100_000))),
                row("Клиенты", count(3), Some(count(4))),
                row("Посещаемость", percent(0.75), Some(percent(0.5))),
                row("Новые", count(2), None),
            ]),
            Lang::Ru,
        );
        let text = String::from_utf8(crate::export::csv(&table)).unwrap();
        assert_eq!(
            text,
            "\u{FEFF}Показатель,Период,Прошлый период,Изменение\r\n\
             Выручка,1500.00,1000.00,0.5\r\n\
             Клиенты,3,4,-0.25\r\n\
             Посещаемость,0.75,0.5,0.25\r\n\
             Новые,2,,\r\n"
        );
        assert_eq!(
            export_table(&response(vec![]), Lang::En).headers,
            ["Metric", "Period", "Previous period", "Change"]
        );
    }

    /// Файл книги [name] из архива XLSX [bytes].
    fn xlsx_part(bytes: &[u8], name: &str) -> String {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    /// Книга Excel по снимку e2e M22 (`table-csv.json`): лист `Data`, заголовки по-русски жирным, строк нет; с
    /// показателями — числа и формат доли `0.0%`.
    #[test]
    fn xlsx_matches_e2e_snapshot() {
        let empty = crate::export::xlsx(&export_table(&response(vec![]), Lang::Ru)).unwrap();
        assert!(xlsx_part(&empty, "xl/workbook.xml").contains(r#"<sheet name="Data""#));
        let strings = xlsx_part(&empty, "xl/sharedStrings.xml");
        for header in ["Показатель", "Период", "Прошлый период", "Изменение"]
        {
            assert!(strings.contains(&format!("<t>{header}</t>")), "{strings}");
        }
        let sheet = xlsx_part(&empty, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains(r#"<row r="1""#) && !sheet.contains(r#"<row r="2""#),
            "{sheet}"
        );
        assert!(xlsx_part(&empty, "xl/styles.xml").contains("<b/>"));

        let rows = vec![row("Клиенты", count(3), Some(count(4)))];
        let filled = crate::export::xlsx(&export_table(&response(rows), Lang::Ru)).unwrap();
        let sheet = xlsx_part(&filled, "xl/worksheets/sheet1.xml");
        assert!(
            sheet.contains("<v>3</v>") && sheet.contains("<v>-0.25</v>"),
            "{sheet}"
        );
        assert!(xlsx_part(&filled, "xl/styles.xml").contains(r#"formatCode="0.0%""#));
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    /// Состояние сервера на базе фикстуры [f] с часами на полдень 27.11.2026.
    fn state(f: &MembershipFixture) -> AppState {
        struct FixedClock(jiff::Timestamp);
        impl athletica_core::clock::Clock for FixedClock {
            fn now(&self) -> jiff::Timestamp {
                self.0
            }
        }
        AppState {
            clock: Arc::new(FixedClock(
                MembershipFixture::noon(date(2026, 11, 27)).unwrap(),
            )),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), f.db.pool.clone()).unwrap()
        }
    }

    /// `маршруты отвечают пустой таблицей владельцу и отказом сотруднику без права` (`ReportsRoutesTest`): период
    /// e2e M22, «сегодня» организации ограничивает период, файл CSV — только заголовки.
    #[tokio::test]
    async fn table_and_export_for_owner_and_denial_without_permission() {
        let f = MembershipFixture::new().await.unwrap();
        let state = state(&f);
        let filter = ReportFilter {
            from: Some(LocalDate(date(2026, 1, 1))),
            to: Some(LocalDate(date(2026, 2, 28))),
            branch_id: None,
        };
        let table = state
            .table(&mut call(), f.ctx.clone(), filter.clone())
            .await
            .unwrap();
        assert_eq!(table, response(vec![]));
        let future = ReportFilter {
            to: Some(LocalDate(date(2026, 11, 28))),
            ..filter.clone()
        };
        let error = state
            .table(&mut call(), f.ctx.clone(), future)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "REPORT_PERIOD_INVALID");

        let mut export_call = call();
        let request = ReportsTableExportRequest {
            filter: filter.clone(),
            format: ExportFormat::Csv,
        };
        let bytes = state
            .table_export(&mut export_call, f.ctx.clone(), request)
            .await
            .unwrap();
        assert_eq!(
            bytes,
            "\u{FEFF}Показатель,Период,Прошлый период,Изменение\r\n".as_bytes()
        );
        assert_eq!(
            export_call.response_headers[header::CONTENT_DISPOSITION],
            "attachment; filename=reports-2026-01-01-2026-02-28.csv"
        );
        let mut xlsx_call = call();
        let request = ReportsTableExportRequest {
            filter: filter.clone(),
            format: ExportFormat::Xlsx,
        };
        let bytes = state
            .table_export(&mut xlsx_call, f.ctx.clone(), request)
            .await
            .unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert_eq!(
            xlsx_call.response_headers[header::CONTENT_TYPE],
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        );

        let mut employee = f.ctx.clone();
        employee.employee.is_owner = false;
        let denied = state
            .table(&mut call(), employee.clone(), ReportFilter::default())
            .await
            .unwrap_err();
        assert_eq!(denied.code(), "PERMISSION_DENIED");
        let request = ReportsTableExportRequest {
            filter: ReportFilter::default(),
            format: ExportFormat::Csv,
        };
        let denied = state
            .table_export(&mut call(), employee.clone(), request)
            .await
            .unwrap_err();
        assert_eq!(denied.code(), "PERMISSION_DENIED");
        employee
            .employee
            .permissions
            .granted
            .insert(UserPermission::CanViewReports);
        assert!(state.table(&mut call(), employee, filter).await.is_ok());
    }
}
