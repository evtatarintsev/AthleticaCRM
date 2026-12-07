//! Вложения сообщения: тип по содержимому, допустимый набор и детерминированное чтение таблиц (`ImportFiles.kt`).
//! CSV читает лексер импорта клиентов (`read::client_import::csv_records`), xlsx — `calamine`.

use std::io::Cursor;

use athletica_core::errors::AppError;
use athletica_core::values::kotlin_trim;
use calamine::{Data, Reader, Xlsx};

use super::source::{ImportSource, SourceCell, SourceRow, SourceSheet};
use crate::assistant::assistant_error;

/// Предел размера одного файла.
pub const MAX_BYTES: i64 = 10 * 1024 * 1024;
/// Предел числа фото в одном сообщении.
pub const MAX_IMAGES: usize = 10;
/// Предел строк данных в одном импорте.
pub const MAX_ROWS: usize = 1000;
/// Предел колонок листа: дальние отформатированные ячейки не раздувают строки.
const MAX_COLUMNS: usize = 200;
/// Запас строк на заголовок и название таблицы над ним.
const HEADER_ROWS: usize = 10;
/// MIME-тип xlsx.
const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// Тип вложения, определённый по содержимому файла.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentKind {
    /// Книга Excel.
    Xlsx,
    /// Текстовая таблица.
    Csv,
    /// Фото (JPEG, PNG, WebP).
    Image,
}

/// Загруженный файл сообщения: имя для ленты, содержимое и определённый тип.
#[derive(Debug, Clone)]
pub struct Attachment {
    /// Исходное имя файла.
    pub name: String,
    /// Содержимое.
    pub bytes: Vec<u8>,
    /// Тип по содержимому.
    pub kind: AttachmentKind,
    /// MIME-тип по содержимому.
    pub mime_type: &'static str,
}

/// Тип [bytes] по сигнатуре, а не по имени; `None` — формат не поддерживается.
pub fn detect(bytes: &[u8]) -> Option<(AttachmentKind, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some((AttachmentKind::Image, "image/jpeg"))
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some((AttachmentKind::Image, "image/png"))
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some((AttachmentKind::Image, "image/webp"))
    } else if bytes.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
        // имена записей zip хранятся несжатыми; прочие zip (docx и т. п.) не поддерживаются
        contains(bytes, b"xl/workbook.xml").then_some((AttachmentKind::Xlsx, XLSX_MIME))
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) || bytes.starts_with(b"%PDF") {
        None
    } else if !bytes.is_empty() && !bytes.iter().take(8192).any(|it| *it == 0) {
        Some((AttachmentKind::Csv, "text/csv"))
    } else {
        None
    }
}

/// Есть ли в [bytes] последовательность [needle].
fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|window| window == needle)
}

/// Допустимы одна таблица или от одного до [`MAX_IMAGES`] изображений одного сообщения.
pub fn check_set(kinds: &[AttachmentKind]) -> Result<(), AppError> {
    let images = kinds
        .iter()
        .filter(|it| **it == AttachmentKind::Image)
        .count();
    if (images >= 1 && images < kinds.len()) || (images == 0 && kinds.len() > 1) {
        return Err(assistant_error("IMPORT_ATTACHMENT_SET"));
    }
    if images > MAX_IMAGES {
        return Err(assistant_error("IMPORT_TOO_MANY_PHOTOS"));
    }
    Ok(())
}

/// Строки таблицы [attachment]: все непустые листы xlsx или строки csv.
pub fn table(attachment: &Attachment) -> Result<ImportSource, AppError> {
    let sheets: Vec<SourceSheet> = match attachment.kind {
        AttachmentKind::Xlsx => xlsx(&attachment.bytes)?,
        AttachmentKind::Csv => csv(&attachment.bytes)?,
        AttachmentKind::Image => return Err(assistant_error("IMPORT_UNSUPPORTED_FORMAT")),
    }
    .into_iter()
    .filter(|sheet| !sheet.rows.is_empty())
    .collect();
    if sheets.is_empty() {
        return Err(assistant_error("IMPORT_FILE_INVALID"));
    }
    let source = ImportSource { sheets };
    check_rows(&source)?;
    Ok(source)
}

/// Лист заведомо длиннее [`MAX_ROWS`] строк данных отклоняется до создания черновика; запас — на заголовок и
/// строки над ним. Точный предел после выбора заголовка проверяет разбор строк.
pub fn check_rows(source: &ImportSource) -> Result<(), AppError> {
    if source
        .sheets
        .iter()
        .any(|sheet| sheet.rows.len() > MAX_ROWS + HEADER_ROWS)
    {
        return Err(assistant_error("IMPORT_TOO_MANY_ROWS"));
    }
    Ok(())
}

/// Записи csv; строка заголовка остаётся обычной строкой, номер строки — номер записи.
fn csv(bytes: &[u8]) -> Result<Vec<SourceSheet>, AppError> {
    let records = read::client_import::csv_records(bytes)
        .map_err(|_| assistant_error("IMPORT_FILE_INVALID"))?;
    let rows = records
        .into_iter()
        .enumerate()
        .map(|(index, cells)| {
            let n = i32::try_from(index + 1).unwrap_or(i32::MAX);
            SourceRow {
                n,
                line: n,
                photo: None,
                cells: cells
                    .into_iter()
                    .map(|value| SourceCell::of(value.filter(|it| !kotlin_trim(it).is_empty())))
                    .collect(),
            }
        })
        .filter(|row| row.cells.iter().any(|cell| cell.value.is_some()))
        .collect();
    Ok(vec![SourceSheet {
        name: String::new(),
        rows,
    }])
}

/// Листы xlsx; лист длиннее предела — `IMPORT_TOO_MANY_ROWS`, негодная книга — `IMPORT_FILE_INVALID`.
fn xlsx(bytes: &[u8]) -> Result<Vec<SourceSheet>, AppError> {
    let invalid = |_| assistant_error("IMPORT_FILE_INVALID");
    let mut workbook = Xlsx::new(Cursor::new(bytes)).map_err(invalid)?;
    let mut sheets = Vec::new();
    for name in workbook.sheet_names() {
        let range = workbook.worksheet_range(&name).map_err(invalid)?;
        let (first_row, first_column) = range.start().unwrap_or((0, 0));
        let mut rows = Vec::new();
        for (offset, row) in range.rows().enumerate() {
            let width = (first_column as usize + row.len()).min(MAX_COLUMNS);
            let mut cells: Vec<SourceCell> = (0..width)
                .map(|column| {
                    let value = column
                        .checked_sub(first_column as usize)
                        .and_then(|index| row.get(index))
                        .and_then(text);
                    SourceCell::of(value)
                })
                .collect();
            if cells.iter().any(|cell| cell.value.is_some()) {
                while cells.last().is_some_and(|cell| cell.value.is_none()) {
                    cells.pop();
                }
                let number = i32::try_from(first_row as usize + offset + 1).unwrap_or(i32::MAX);
                rows.push(SourceRow {
                    n: number,
                    line: number,
                    photo: None,
                    cells,
                });
                if rows.len() > MAX_ROWS + HEADER_ROWS {
                    return Err(assistant_error("IMPORT_TOO_MANY_ROWS"));
                }
            }
        }
        sheets.push(SourceSheet { name, rows });
    }
    Ok(sheets)
}

/// Текст ячейки xlsx в виде, пригодном для разбора: даты — календарные ISO-даты, числа — без экспоненты, чтобы
/// телефон не стал `8.9E10`; пустая ячейка и ошибка — `None`.
fn text(cell: &Data) -> Option<String> {
    let text = match cell {
        Data::Empty | Data::Error(_) => return None,
        Data::String(value) | Data::DateTimeIso(value) | Data::DurationIso(value) => value.clone(),
        Data::Int(value) => value.to_string(),
        Data::Float(value) => value.to_string(),
        Data::Bool(value) => value.to_string(),
        Data::DateTime(value) => {
            let (year, month, day, ..) = value.to_ymd_hms_milli();
            jiff::civil::Date::new(
                i16::try_from(year).ok()?,
                i8::try_from(month).ok()?,
                i8::try_from(day).ok()?,
            )
            .ok()?
            .to_string()
        }
    };
    Some(kotlin_trim(&text).to_owned()).filter(|it| !it.is_empty())
}

#[cfg(test)]
mod tests {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    use super::*;

    fn attachment(bytes: Vec<u8>) -> Attachment {
        let (kind, mime_type) = detect(&bytes).unwrap();
        Attachment {
            name: "file".into(),
            bytes,
            kind,
            mime_type,
        }
    }

    fn values(sheet: &SourceSheet) -> Vec<(i32, Vec<Option<&str>>)> {
        sheet
            .rows
            .iter()
            .map(|row| {
                (
                    row.n,
                    row.cells.iter().map(|cell| cell.value.as_deref()).collect(),
                )
            })
            .collect()
    }

    /// Книга с листом «Клиенты»: название, пустая строка, заголовок, телефон числом и дата рождения.
    pub(crate) fn workbook() -> Vec<u8> {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet().set_name("Клиенты").unwrap();
        sheet.write(0, 0, "Список клиентов").unwrap();
        sheet.write(2, 0, "ФИО").unwrap();
        sheet.write(2, 1, "Телефон").unwrap();
        sheet.write(2, 2, "Дата рождения").unwrap();
        sheet.write(3, 0, " Иванов Иван ").unwrap();
        sheet.write(3, 1, 89091302211_f64).unwrap();
        let date = ExcelDateTime::from_ymd(2012, 5, 4).unwrap();
        sheet
            .write_datetime_with_format(3, 2, &date, &Format::new().set_num_format("dd.mm.yyyy"))
            .unwrap();
        sheet.write(4, 1, 1.5).unwrap();
        sheet.write(4, 3, true).unwrap();
        book.add_worksheet().set_name("Пустой").unwrap();
        book.save_to_buffer().unwrap()
    }

    #[test]
    fn detects_type_by_content() {
        assert_eq!(detect(&[0xFF, 0xD8, 0xFF, 1]).unwrap().1, "image/jpeg");
        assert_eq!(detect(&[0x89, 0x50, 0x4E, 0x47, 1]).unwrap().1, "image/png");
        assert_eq!(detect(b"RIFF\0\0\0\0WEBPVP8 ").unwrap().1, "image/webp");
        assert_eq!(detect(&workbook()).unwrap().0, AttachmentKind::Xlsx);
        assert_eq!(
            detect("ФИО;Пол\n".as_bytes()).unwrap().0,
            AttachmentKind::Csv
        );
        assert!(detect(b"%PDF-1.4").is_none());
        assert!(detect(&[0xD0, 0xCF, 0x11, 0xE0, 1]).is_none());
        assert!(detect(&[0x50, 0x4B, 0x03, 0x04, b'w', b'o', b'r', b'd']).is_none());
        assert!(detect(&[0, 1, 2, 3]).is_none());
        assert!(detect(&[]).is_none());
    }

    #[test]
    fn checks_attachment_set() {
        use AttachmentKind::{Csv, Image, Xlsx};
        assert!(check_set(&[Csv]).is_ok());
        assert!(check_set(&[Image; 10]).is_ok());
        let code = |kinds: &[AttachmentKind]| check_set(kinds).unwrap_err().code().to_owned();
        assert_eq!(code(&[Csv, Image]), "ASSISTANT_IMPORT_ATTACHMENT_SET");
        assert_eq!(code(&[Csv, Xlsx]), "ASSISTANT_IMPORT_ATTACHMENT_SET");
        assert_eq!(code(&[Image; 11]), "ASSISTANT_IMPORT_TOO_MANY_PHOTOS");
    }

    #[test]
    fn reads_xlsx_rows_with_iso_dates_and_plain_numbers() {
        let source = table(&attachment(workbook())).unwrap();
        assert_eq!(source.sheets.len(), 1);
        let sheet = &source.sheets[0];
        assert_eq!(sheet.name, "Клиенты");
        assert_eq!(
            values(sheet),
            [
                (1, vec![Some("Список клиентов")]),
                (3, vec![Some("ФИО"), Some("Телефон"), Some("Дата рождения")]),
                (
                    4,
                    vec![Some("Иванов Иван"), Some("89091302211"), Some("2012-05-04")]
                ),
                (5, vec![None, Some("1.5"), None, Some("true")]),
            ]
        );
    }

    /// Книги fastexcel из тестов Kotlin и типовые ячейки (логические, числа, проценты, даты разными форматами, время)
    /// читаются так же, как `ImportFiles.table` Kotlin; генератор — `tests/fixtures/GenerateRustXlsxFixture.kt`.
    #[test]
    fn reads_kotlin_xlsx_fixtures_like_kotlin() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/kotlin_assistant_xlsx");
        let expected: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(dir.join("expected.json")).unwrap()).unwrap();
        assert_eq!(expected.len(), 3);
        expected.iter().for_each(|book| {
            let file = book["file"].as_str().unwrap();
            let source = table(&attachment(std::fs::read(dir.join(file)).unwrap())).unwrap();
            assert_eq!(
                serde_json::to_value(&source).unwrap(),
                book["source"],
                "{file}"
            );
        });
    }

    #[test]
    fn reads_csv_records_and_rejects_broken_files() {
        let source = table(&attachment(
            "Список;\n\nФИО;Пол\n;\nИван; м\n".as_bytes().to_vec(),
        ))
        .unwrap();
        assert_eq!(
            values(&source.sheets[0]),
            [
                (1, vec![Some("Список"), None]),
                (2, vec![Some("ФИО"), Some("Пол")]),
                (4, vec![Some("Иван"), Some(" м")]),
            ]
        );
        let code = |bytes: &[u8]| {
            table(&attachment(bytes.to_vec()))
                .unwrap_err()
                .code()
                .to_owned()
        };
        assert_eq!(code(b"\"broken"), "ASSISTANT_IMPORT_FILE_INVALID");
        assert_eq!(code(b";;\n"), "ASSISTANT_IMPORT_FILE_INVALID");
        let long: String = (0..=1010).map(|n| format!("Клиент {n}\n")).collect();
        assert_eq!(code(long.as_bytes()), "ASSISTANT_IMPORT_TOO_MANY_ROWS");
        let mut zip = vec![0x50, 0x4B, 0x03, 0x04];
        zip.extend_from_slice(b"xl/workbook.xml broken");
        assert_eq!(code(&zip), "ASSISTANT_IMPORT_FILE_INVALID");
    }
}
