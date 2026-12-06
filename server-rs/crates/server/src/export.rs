//! Табличные выгрузки CSV и Excel — аналог `routes/export/TableExport.kt`.
//!
//! CSV пишется как `CSVFormat.DEFAULT` commons-csv (кавычки по правилу `QuoteMode.MINIMAL`, строки через CRLF)
//! в UTF-8 с BOM; книга Excel — один лист `Data` с жирным заголовком и числовыми ячейками сумм, чисел, долей и дат.

use api::generated::models::ExportFormat;
use api::support::Call;
use athletica_core::errors::AppError;
use athletica_core::money::Money;
use axum::http::{HeaderValue, header};
use jiff::civil::Date;
use rust_decimal::Decimal;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

/// Ячейка выгрузки: тип определяет запись в CSV и формат ячейки в Excel.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportCell {
    /// Текст; в CSV экранируется от формул апострофом.
    Text(String),
    /// Целое число.
    Number(i64),
    /// Доля: `0.125` — 12,5%; только конечное число, в Excel — формат `0.0%`.
    Percent(f64),
    /// Денежная сумма: числом без символа валюты, в Excel — с форматом валюты.
    Amount(Money),
    /// Дата.
    Day(Date),
    /// Пустая ячейка.
    Empty,
}

/// Текстовая ячейка из [value]; пустая строка или `None` — пустая ячейка.
pub fn text_cell(value: Option<String>) -> ExportCell {
    match value {
        Some(value) if !value.is_empty() => ExportCell::Text(value),
        _ => ExportCell::Empty,
    }
}

/// Таблица выгрузки: заголовки и строки той же длины.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportTable {
    /// Заголовки колонок.
    pub headers: Vec<String>,
    /// Строки таблицы.
    pub rows: Vec<Vec<ExportCell>>,
}

/// Параметр `format` запроса выгрузки.
#[derive(serde::Deserialize)]
struct FormatQuery {
    /// Расширение файла: `csv` или `xlsx`.
    format: Option<String>,
}

/// Формат выгрузки по параметру `format` запроса [call]: `xlsx` без учёта регистра — Excel, иначе CSV
/// (`exportFormat`).
fn is_xlsx(call: &Call) -> bool {
    api::support::query::<FormatQuery>(call)
        .ok()
        .and_then(|it| it.format)
        .is_some_and(|it| it.to_lowercase() == "xlsx")
}

/// Файл [filename] (без расширения) с таблицей [table] в формате из запроса [call]: ставит заголовки ответа
/// и возвращает содержимое — `RoutingCall.exportFile`.
pub fn export_file(
    call: &mut Call,
    filename: &str,
    table: &ExportTable,
) -> Result<Vec<u8>, AppError> {
    let format = if is_xlsx(call) {
        ExportFormat::Xlsx
    } else {
        ExportFormat::Csv
    };
    export_file_as(call, filename, format, table)
}

/// Файл [filename] (без расширения) с таблицей [table] в формате [format] из тела запроса [call]: ставит
/// заголовки ответа и возвращает содержимое — `RoutingCall.exportFile(filename, format, table)`.
pub fn export_file_as(
    call: &mut Call,
    filename: &str,
    format: ExportFormat,
    table: &ExportTable,
) -> Result<Vec<u8>, AppError> {
    let (content_type, extension, bytes) = if format == ExportFormat::Xlsx {
        let content_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        (content_type, "xlsx", xlsx(table)?)
    } else {
        ("text/csv; charset=UTF-8", "csv", csv(table))
    };
    call.response_headers
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    let disposition = format!("attachment; filename={filename}.{extension}");
    call.response_headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&disposition).map_err(|err| AppError::Internal(err.into()))?,
    );
    Ok(bytes)
}

/// CSV в UTF-8 с BOM: текст, который табличный редактор принял бы за формулу, — с апострофом.
pub fn csv(table: &ExportTable) -> Vec<u8> {
    let mut out = String::from("\u{FEFF}");
    let mut record = |fields: &mut dyn Iterator<Item = String>| {
        fields.enumerate().for_each(|(index, field)| {
            if index > 0 {
                out.push(',');
            }
            csv_field(&field, index == 0, &mut out);
        });
        out.push_str("\r\n");
    };
    record(&mut table.headers.iter().cloned());
    table
        .rows
        .iter()
        .for_each(|row| record(&mut row.iter().map(csv_value)));
    out.into_bytes()
}

/// Поле CSV по правилу `QuoteMode.MINIMAL` commons-csv: в кавычках пустое первое поле записи, поле с первым
/// символом до `#`, с переводом строки, кавычкой или запятой и с последним символом до пробела включительно.
fn csv_field(value: &str, first: bool, out: &mut String) {
    let quote = match value.chars().next() {
        None => first,
        Some(c) if c <= '#' => true,
        Some(_) => {
            value.contains(['\n', '\r', '"', ','])
                || value.chars().next_back().is_some_and(|c| c <= ' ')
        }
    };
    if quote {
        out.push('"');
        out.push_str(&value.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(value);
    }
}

/// Первые символы, с которых табличный редактор начинает формулу.
const FORMULA_STARTS: [char; 4] = ['=', '+', '-', '@'];

/// Управляющие символы в начале значения, которые тоже ведут к формуле.
const CONTROL_STARTS: [char; 3] = ['\t', '\r', '\n'];

/// Значение ячейки для CSV.
fn csv_value(cell: &ExportCell) -> String {
    match cell {
        ExportCell::Text(value) => {
            let formula = value
                .trim_start_matches(athletica_core::values::is_kotlin_whitespace)
                .starts_with(FORMULA_STARTS)
                || value.starts_with(CONTROL_STARTS);
            if formula {
                format!("'{value}")
            } else {
                value.clone()
            }
        }
        ExportCell::Number(value) => value.to_string(),
        ExportCell::Percent(value) => plain(*value),
        ExportCell::Amount(money) => decimal(*money).to_string(),
        ExportCell::Day(date) => date.to_string(),
        ExportCell::Empty => String::new(),
    }
}

/// Доля без экспоненты и лишних нулей, как `BigDecimal.valueOf(value).stripTrailingZeros().toPlainString()`:
/// кратчайшая запись `Double.toString`, у нуля — без знака.
fn plain(value: f64) -> String {
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

/// Сумма в основных единицах валюты с дробной частью валюты (`-1000.00`).
fn decimal(money: Money) -> Decimal {
    money.to_db()
}

/// Книга Excel с одним листом: заголовок жирный, суммы и даты — числовые ячейки с форматом.
pub fn xlsx(table: &ExportTable) -> Result<Vec<u8>, AppError> {
    xlsx_book(table).map_err(|err| AppError::Internal(err.into()))
}

/// Книга Excel [table]; ошибка — сбой записи книги.
fn xlsx_book(table: &ExportTable) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Data")?;
    let bold = Format::new().set_bold();
    let day = Format::new().set_num_format("yyyy-mm-dd");
    let percent = Format::new().set_num_format("0.0%");
    for (column, header) in (0u16..).zip(&table.headers) {
        sheet.write_string_with_format(0, column, header, &bold)?;
    }
    for (row, cells) in (1u32..).zip(&table.rows) {
        for (column, cell) in (0u16..).zip(cells) {
            match cell {
                ExportCell::Text(value) => {
                    sheet.write_string(row, column, value)?;
                }
                ExportCell::Number(value) => {
                    sheet.write_number(row, column, *value as f64)?;
                }
                ExportCell::Percent(value) => {
                    sheet.write_number_with_format(row, column, *value, &percent)?;
                }
                ExportCell::Amount(money) => {
                    let format = Format::new().set_num_format(excel_format(*money));
                    let value = money.minor_units as f64
                        / 10f64.powi(money.currency.fraction_digits() as i32);
                    sheet.write_number_with_format(row, column, value, &format)?;
                }
                ExportCell::Day(date) => {
                    let value = ExcelDateTime::from_ymd(
                        u16::try_from(date.year()).unwrap_or_default(),
                        u8::try_from(date.month()).unwrap_or_default(),
                        u8::try_from(date.day()).unwrap_or_default(),
                    )?;
                    sheet.write_datetime_with_format(row, column, &value, &day)?;
                }
                ExportCell::Empty => {}
            }
        }
    }
    for (column, header) in (0u16..).zip(&table.headers) {
        let width = table
            .rows
            .iter()
            .filter_map(|row| row.get(usize::from(column)))
            .map(width)
            .chain(std::iter::once(header.encode_utf16().count()))
            .max()
            .unwrap_or_default();
        sheet.set_column_width(column, (width + 2).clamp(8, 60) as f64)?;
    }
    workbook.save_to_buffer()
}

/// Примерная ширина ячейки в символах для подбора ширины колонки.
fn width(cell: &ExportCell) -> usize {
    match cell {
        ExportCell::Text(value) => value.encode_utf16().count(),
        ExportCell::Amount(money) => decimal(*money).to_string().len() + 4,
        ExportCell::Empty => 0,
        ExportCell::Day(_) | ExportCell::Number(_) | ExportCell::Percent(_) => {
            csv_value(cell).len()
        }
    }
}

/// Числовой формат Excel суммы: разряды, дробная часть валюты и её символ.
fn excel_format(money: Money) -> String {
    let digits = money.currency.fraction_digits() as usize;
    let fraction = if digits > 0 {
        format!(".{}", "0".repeat(digits))
    } else {
        String::new()
    };
    format!("#,##0{fraction}\\ \"{}\"", money.currency.symbol())
}

#[cfg(test)]
mod tests {
    use athletica_core::money::Currency;
    use jiff::civil::date;

    use super::*;

    fn table() -> ExportTable {
        ExportTable {
            headers: vec!["Имя".into(), "Баланс".into(), "Дата".into()],
            rows: vec![
                vec![
                    ExportCell::Text("=HYPERLINK(\"x\")".into()),
                    ExportCell::Amount(Money::new(-100_000, Currency::Rub)),
                    ExportCell::Day(date(2026, 1, 2)),
                ],
                vec![
                    ExportCell::Text("Иванов, Пётр ".into()),
                    ExportCell::Amount(Money::new(5, Currency::Rub)),
                    ExportCell::Empty,
                ],
                vec![
                    ExportCell::Empty,
                    text_cell(Some(String::new())),
                    ExportCell::Text("#1".into()),
                ],
            ],
        }
    }

    #[test]
    fn csv_like_commons_csv_with_formula_guard() {
        let text = String::from_utf8(csv(&table())).unwrap();
        assert_eq!(
            text,
            "\u{FEFF}Имя,Баланс,Дата\r\n\
             \"'=HYPERLINK(\"\"x\"\")\",-1000.00,2026-01-02\r\n\
             \"Иванов, Пётр \",0.05,\r\n\
             \"\",,\"#1\"\r\n"
        );
    }

    /// Байты эталона получены `CSVPrinter(CSVFormat.DEFAULT)` commons-csv 1.14.1 с защитой `TableExport.kt`.
    #[test]
    fn csv_bytes_match_commons_csv_on_tricky_values() {
        let text = |values: [&str; 5]| values.map(|it| ExportCell::Text(it.into())).to_vec();
        let table = ExportTable {
            headers: ["Имя", "a,b", "", "#x", " lead"].map(String::from).to_vec(),
            rows: vec![
                text(["=1+1", "+7 900", "-5", "@a", " =x"]),
                text(["\tx", "\rx", "\nx", "a\nb", "a\"b"]),
                text(["a,b", "trail ", "trail\t", "#hash", "!bang"]),
                vec![
                    ExportCell::Text("\"quoted".into()),
                    ExportCell::Empty,
                    ExportCell::Text("\u{A0}=x".into()),
                    ExportCell::Text("日本".into()),
                    ExportCell::Text("😀 ".into()),
                ],
                vec![
                    ExportCell::Empty,
                    ExportCell::Text("x".into()),
                    ExportCell::Text("a\u{85}".into()),
                    ExportCell::Text("\u{2007}-1".into()),
                    ExportCell::Text("$".into()),
                ],
                vec![
                    ExportCell::Amount(Money::new(-100_000, Currency::Rub)),
                    ExportCell::Day(date(2026, 1, 2)),
                    ExportCell::Empty,
                    ExportCell::Empty,
                    ExportCell::Empty,
                ],
            ],
        };
        let golden = "efbbbfd098d0bcd18f2c22612c62222c2c222378222c22206c656164220d0a273d312b312c272b37203930302c272d352c2740612c27203d780d0a2709782c22270d78222c22270a78222c22610a62222c2261222262220d0a22612c62222c22747261696c20222c22747261696c09222c222368617368222c222162616e67220d0a22222271756f746564222c2c27c2a03d782ce697a5e69cac2c22f09f988020220d0a22222c782c61c2852c27e280872d312c240d0a2d313030302e30302c323032362d30312d30322c2c2c0d0a";
        let hex: String = csv(&table).iter().map(|it| format!("{it:02x}")).collect();
        assert_eq!(hex, golden);
    }

    #[test]
    fn xlsx_is_a_zip_book() {
        let bytes = xlsx(&table()).unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert_eq!(
            excel_format(Money::new(1, Currency::Rub)),
            "#,##0.00\\ \"₽\""
        );
    }
}
