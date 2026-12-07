//! Импорт клиентов: разбор CSV и превью файла — аналог `read/clients/import/CsvReader.kt` и
//! `ImportClientsParse.kt`.
//!
//! CSV разбирается своим лексером по правилам commons-csv 1.14 (`CSVFormat.DEFAULT` с выбранным разделителем,
//! заголовок — первая запись, пустые строки пропускаются), а не крейтом `csv`: тот молча принимает незакрытую
//! кавычку и символы после закрывающей, а Kotlin отвечает на них `CSV_PARSE_FAILED`. Тексты ошибок — русские
//! при любом языке, как в Kotlin.

use api::generated::models::ClientImportParseResponse;
use athletica_core::errors::AppError;
use athletica_core::values::kotlin_trim;
use indexmap::IndexMap;

/// Сколько строк файла показывается в превью — `ClientImportParseLimits.SAMPLE_ROWS_LIMIT`.
const SAMPLE_ROWS_LIMIT: usize = 10;

/// Сколько уникальных значений колонки показывается в превью — `ClientImportParseLimits.UNIQUE_VALUES_LIMIT`.
const UNIQUE_VALUES_LIMIT: usize = 200;

/// Разделители, из которых выбирается разделитель файла.
const SUPPORTED_DELIMITERS: [char; 3] = [';', ',', '\t'];

/// Разобранный CSV: заголовки в порядке появления и строки данных.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvTable {
    /// Заголовки колонок (повторы допустимы, как `DuplicateHeaderMode.ALLOW_ALL`).
    pub headers: Vec<String>,
    /// Строки: по значению на каждый заголовок, пустое и отсутствующее — `None`.
    pub rows: Vec<Vec<Option<String>>>,
}

/// Разбирает [bytes] как CSV — `CsvReader.parse`: кодировка — UTF-8 с BOM, UTF-8, иначе Windows-1251;
/// разделитель — тот из `;`, `,`, табуляции, которого больше в первой непустой строке. Колонка без заголовка —
/// `CSV_INVALID_HEADER`, битая структура — `CSV_PARSE_FAILED`.
pub fn parse_csv(bytes: &[u8]) -> Result<CsvTable, AppError> {
    let text = decode(bytes);
    let mut lexer = Lexer {
        chars: text.chars().peekable(),
        delimiter: detect_delimiter(&text),
    };
    let Some(headers) = lexer.next_record()? else {
        return Ok(CsvTable {
            headers: Vec::new(),
            rows: Vec::new(),
        });
    };
    if headers.iter().any(|it| java_trim(it).is_empty()) {
        return Err(AppError::domain(
            "CSV_INVALID_HEADER",
            "В CSV есть колонка без заголовка",
        ));
    }
    let mut rows = Vec::new();
    while let Some(mut record) = lexer.next_record()? {
        record.resize(headers.len(), String::new());
        rows.push(
            record
                .into_iter()
                .map(|value| (!value.is_empty()).then_some(value))
                .collect(),
        );
    }
    Ok(CsvTable { headers, rows })
}

/// Все непустые записи [bytes] без выделения заголовка — `CsvReader.records` (импорт ассистента): строку
/// заголовка выбирает вызывающий код, потому что над ней бывают название и пустые строки. Пустые значения — `None`;
/// битая структура — `CSV_PARSE_FAILED`.
pub fn csv_records(bytes: &[u8]) -> Result<Vec<Vec<Option<String>>>, AppError> {
    let text = decode(bytes);
    let mut lexer = Lexer {
        chars: text.chars().peekable(),
        delimiter: detect_delimiter(&text),
    };
    let mut records = Vec::new();
    while let Some(record) = lexer.next_record()? {
        records.push(
            record
                .into_iter()
                .map(|value| (!value.is_empty()).then_some(value))
                .collect(),
        );
    }
    Ok(records)
}

/// Превью файла [original_name] по разобранной таблице [table] — `importClientsParse`: заголовки, первые строки и
/// уникальные непустые значения каждой колонки. Файл без заголовков — `CSV_EMPTY_HEADER`.
pub fn preview(
    original_name: &str,
    table: CsvTable,
) -> Result<ClientImportParseResponse, AppError> {
    athletica_core::ensure!(
        !table.headers.is_empty(),
        "CSV_EMPTY_HEADER",
        "В CSV нет заголовков"
    );
    let mut unique_values_per_column = IndexMap::new();
    for (index, header) in table.headers.iter().enumerate() {
        let mut unique: Vec<String> = Vec::new();
        for value in table.rows.iter().filter_map(|row| row[index].as_ref()) {
            if unique.len() == UNIQUE_VALUES_LIMIT {
                break;
            }
            if !kotlin_trim(value).is_empty() && !unique.contains(value) {
                unique.push(value.clone());
            }
        }
        unique_values_per_column.insert(header.clone(), unique);
    }
    Ok(ClientImportParseResponse {
        original_name: original_name.to_owned(),
        total_rows: i32::try_from(table.rows.len()).unwrap_or(i32::MAX),
        columns: table.headers,
        sample_rows: table.rows.into_iter().take(SAMPLE_ROWS_LIMIT).collect(),
        unique_values_per_column,
    })
}

/// Текст файла: UTF-8 без BOM, строгий UTF-8, иначе Windows-1251.
fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(rest).into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1251
            .decode_without_bom_handling(bytes)
            .0
            .into_owned(),
    }
}

/// Разделитель по первой непустой строке [text]: при равенстве побеждает стоящий раньше в
/// [`SUPPORTED_DELIMITERS`], ни одного — запятая.
fn detect_delimiter(text: &str) -> char {
    let Some(line) = text
        .split(['\r', '\n'])
        .find(|it| !kotlin_trim(it).is_empty())
    else {
        return ',';
    };
    let count = |delimiter: char| line.chars().filter(|it| *it == delimiter).count();
    let mut best = ',';
    let mut best_count = 0;
    for delimiter in SUPPORTED_DELIMITERS {
        if count(delimiter) > best_count {
            best = delimiter;
            best_count = count(delimiter);
        }
    }
    best
}

/// Строка без символов не больше пробела по краям — Java `String.trim()` (`CSVFormat.isBlank`).
fn java_trim(value: &str) -> &str {
    value.trim_matches(|c: char| c <= ' ')
}

/// Ошибка структуры CSV — `CSV_PARSE_FAILED`.
fn parse_failed() -> AppError {
    AppError::domain("CSV_PARSE_FAILED", "Не удалось разобрать CSV")
}

/// Лексер записей CSV по правилам `Lexer`/`CSVParser` commons-csv: кавычка `"` (удвоенная — символ кавычки),
/// без escape-символа, конец строки — `\r\n`, `\n` или `\r`, пустые строки пропускаются.
struct Lexer<I: Iterator<Item = char>> {
    /// Символы текста.
    chars: std::iter::Peekable<I>,
    /// Разделитель полей.
    delimiter: char,
}

/// Чем закончилось поле.
enum FieldEnd {
    /// Разделитель: дальше следующее поле записи.
    Delimiter,
    /// Конец строки или файла: запись закончена.
    Record,
}

impl<I: Iterator<Item = char>> Lexer<I> {
    /// Следующая запись; `None` — записей больше нет.
    fn next_record(&mut self) -> Result<Option<Vec<String>>, AppError> {
        while let Some(c) = self.chars.peek().copied() {
            if c != '\r' && c != '\n' {
                break;
            }
            self.chars.next();
            self.end_of_line(c);
        }
        if self.chars.peek().is_none() {
            return Ok(None);
        }
        let mut record = Vec::new();
        loop {
            let (value, end) = self.field()?;
            record.push(value);
            if let FieldEnd::Record = end {
                return Ok(Some(record));
            }
        }
    }

    /// Дочитывает перевод строки, начатый символом [c]: `\r\n` — один конец строки.
    fn end_of_line(&mut self, c: char) {
        if c == '\r' && self.chars.peek() == Some(&'\n') {
            self.chars.next();
        }
    }

    /// Поле и то, чем оно закончилось.
    fn field(&mut self) -> Result<(String, FieldEnd), AppError> {
        let mut value = String::new();
        if self.chars.peek() == Some(&'"') {
            self.chars.next();
            loop {
                match self.chars.next() {
                    None => return Err(parse_failed()),
                    Some('"') if self.chars.peek() == Some(&'"') => {
                        self.chars.next();
                        value.push('"');
                    }
                    Some('"') => return self.after_quoted(value),
                    Some(c) => value.push(c),
                }
            }
        }
        loop {
            match self.chars.next() {
                None => return Ok((value, FieldEnd::Record)),
                Some(c) if c == self.delimiter => return Ok((value, FieldEnd::Delimiter)),
                Some(c @ ('\r' | '\n')) => {
                    self.end_of_line(c);
                    return Ok((value, FieldEnd::Record));
                }
                Some(c) => value.push(c),
            }
        }
    }

    /// Хвост после закрывающей кавычки поля [value]: пробелы пропускаются, иной символ до разделителя или конца
    /// строки — ошибка.
    fn after_quoted(&mut self, value: String) -> Result<(String, FieldEnd), AppError> {
        loop {
            match self.chars.next() {
                None => return Ok((value, FieldEnd::Record)),
                Some(c) if c == self.delimiter => return Ok((value, FieldEnd::Delimiter)),
                Some(c @ ('\r' | '\n')) => {
                    self.end_of_line(c);
                    return Ok((value, FieldEnd::Record));
                }
                Some(c) if c.is_whitespace() => {}
                Some(_) => return Err(parse_failed()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Строки таблицы как `Option<&str>` для сравнения.
    fn rows(table: &CsvTable) -> Vec<Vec<Option<&str>>> {
        table
            .rows
            .iter()
            .map(|row| row.iter().map(Option::as_deref).collect())
            .collect()
    }

    fn error_code(csv: &str) -> String {
        parse_csv(csv.as_bytes()).unwrap_err().code().to_owned()
    }

    #[test]
    fn parses_semicolon_separated() {
        let table = parse_csv("ФИО;Пол\nИванов;Мужской\nПетрова;Женский".as_bytes()).unwrap();
        assert_eq!(table.headers, ["ФИО", "Пол"]);
        assert_eq!(
            rows(&table),
            [
                [Some("Иванов"), Some("Мужской")],
                [Some("Петрова"), Some("Женский")]
            ]
        );
    }

    #[test]
    fn parses_comma_separated() {
        let table = parse_csv(b"Name,Gender\nJohn,Male\nJane,Female\n").unwrap();
        assert_eq!(table.headers, ["Name", "Gender"]);
        assert_eq!(table.rows.len(), 2);
    }

    #[test]
    fn parses_utf8_with_bom() {
        let bytes = [
            b"\xEF\xBB\xBF".as_slice(),
            "ФИО;Пол\nИванов;Мужской\n".as_bytes(),
        ]
        .concat();
        let table = parse_csv(&bytes).unwrap();
        assert_eq!(table.headers, ["ФИО", "Пол"]);
        assert_eq!(rows(&table)[0], [Some("Иванов"), Some("Мужской")]);
    }

    #[test]
    fn parses_windows_1251() {
        let (bytes, _, _) = encoding_rs::WINDOWS_1251.encode("ФИО;Пол\nИванов;Мужской\n");
        let table = parse_csv(&bytes).unwrap();
        assert_eq!(table.headers, ["ФИО", "Пол"]);
        assert_eq!(rows(&table)[0], [Some("Иванов"), Some("Мужской")]);
    }

    #[test]
    fn empty_cells_become_none() {
        let table = parse_csv("ФИО;Дата\nИванов;\nПетров;15.11.2019\n".as_bytes()).unwrap();
        assert_eq!(rows(&table)[0][1], None);
        assert_eq!(rows(&table)[1][1], Some("15.11.2019"));
    }

    #[test]
    fn column_without_header_is_domain_error() {
        assert_eq!(
            error_code("ФИО;;Пол\nИванов;1;Мужской\n"),
            "CSV_INVALID_HEADER"
        );
        assert_eq!(error_code("ФИО; \nИванов;1\n"), "CSV_INVALID_HEADER");
    }

    #[test]
    fn unclosed_quote_is_domain_error() {
        assert_eq!(
            error_code("ФИО;Пол\n\"Иванов;Мужской\n"),
            "CSV_PARSE_FAILED"
        );
        assert_eq!(
            error_code("ФИО;Пол\n\"Иванов\"x;Мужской\n"),
            "CSV_PARSE_FAILED"
        );
    }

    #[test]
    fn follows_commons_csv_record_rules() {
        let csv = "\r\nФИО;Комментарий;Лишняя\r\n\r\n\"Иванов; \"\"Ваня\"\"\" ;\"две\nстроки\"\r\nПетров\nСидоров;a\"b;c;d\n;";
        let table = parse_csv(csv.as_bytes()).unwrap();
        assert_eq!(table.headers, ["ФИО", "Комментарий", "Лишняя"]);
        assert_eq!(
            rows(&table),
            [
                vec![Some("Иванов; \"Ваня\""), Some("две\nстроки"), None],
                vec![Some("Петров"), None, None],
                vec![Some("Сидоров"), Some("a\"b"), Some("c")],
                vec![None, None, None],
            ]
        );
    }

    #[test]
    fn duplicate_headers_are_kept_and_delimiter_ties_prefer_semicolon() {
        let table = parse_csv(b"a;a,b\n1;2,3\n").unwrap();
        assert_eq!(table.headers, ["a", "a,b"]);
        assert_eq!(rows(&table), [[Some("1"), Some("2,3")]]);
    }

    #[test]
    fn empty_file_has_no_headers() {
        let table = parse_csv(b"\n\n").unwrap();
        assert!(table.headers.is_empty());
        assert_eq!(
            preview("a.csv", table).unwrap_err().code(),
            "CSV_EMPTY_HEADER"
        );
    }

    #[test]
    fn preview_collects_samples_and_unique_values() {
        let mut csv = String::from("ФИО;Пол\n");
        (0..12).for_each(|i| csv.push_str(&format!("Клиент {i};{}\n", ["М", " ", "Ж"][i % 3])));
        let response = preview("clients.csv", parse_csv(csv.as_bytes()).unwrap()).unwrap();
        assert_eq!(response.original_name, "clients.csv");
        assert_eq!(response.total_rows, 12);
        assert_eq!(response.columns, ["ФИО", "Пол"]);
        assert_eq!(response.sample_rows.len(), 10);
        assert_eq!(response.unique_values_per_column["Пол"], ["М", "Ж"]);
        assert_eq!(response.unique_values_per_column["ФИО"].len(), 12);
    }
}
