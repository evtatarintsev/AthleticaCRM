//! Паритет JSON с Kotlin `serverJson`: входы и результаты разбора и обратной записи из
//! `fixtures/kotlin_json.json` (генератор — `fixtures/GenerateRustJsonFixture.kt`, запуск описан в его KDoc).
//!
//! На каждый вход Rust должен отклонить то, что отклоняет Kotlin (`output: null`), и записать принятое
//! байт в байт так же: значения по умолчанию, явные `null`, порядок полей, дискриминатор union'а, даты.
#![allow(clippy::unwrap_used, reason = "тест: падение и есть провал")]

use api::generated::models::{
    AdjustAdvanceRequest, AssistantBlock, AssistantClientPayload, AttendanceSessionSchema,
    AuditLogItem, ClientAppSessionSchema, ClientContactInput, CreateScheduleWidgetRequest,
    DisplaySettings, MedicalCertificateSchema,
};
use athletica_core::ids::ClientId;
use athletica_core::time::{Instant, LocalDate, LocalTime};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Случаи Kotlin: вход и запись после разбора либо `None`, если вход отклонён.
fn cases(section: &str, name: &str) -> Vec<(String, Option<String>)> {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/kotlin_json.json")).unwrap();
    fixture[section][name]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            (
                case["input"].as_str().unwrap().to_owned(),
                case["output"].as_str().map(str::to_owned),
            )
        })
        .collect()
}

/// Сверяет разбор и запись типа `T` со случаями Kotlin [name] из раздела [section]; возвращает расхождения.
fn mismatches<T: Serialize + DeserializeOwned>(section: &str, name: &str) -> Vec<String> {
    cases(section, name)
        .into_iter()
        .filter_map(|(input, kotlin)| {
            // как support::json роутера: текст — в Value, из него — T
            let rust = serde_json::from_str(&input)
                .ok()
                .and_then(|value| api::support::from_json::<T>(value).ok())
                .map(|value| serde_json::to_string(&value).unwrap());
            (rust != kotlin).then(|| format!("{name} {input}: Kotlin {kotlin:?}, Rust {rust:?}"))
        })
        .collect()
}

/// Отличия, которые Rust сознательно не повторяет (server-rs/README.md, «Сгенерированный код»):
/// kotlinx читает примитивы шире JSON — число и `true`/`false` в кавычках, `TRUE`, целое `1e2`, serde — 400;
/// год из пяти цифр вне диапазона jiff.
const KNOWN_DIFFERENCES: [&str; 5] = [
    r#"{"type":"PHONE","value":"1","isPrimary":"true"}"#,
    r#""isPrimary":TRUE"#,
    r#""minorUnits":1e2"#,
    r#""minorUnits":"100""#,
    "+10000-01-01",
];

#[test]
fn json_parses_and_writes_like_kotlin() {
    let failures = [
        mismatches::<LocalDate>("scalars", "LocalDate"),
        mismatches::<LocalTime>("scalars", "LocalTime"),
        mismatches::<Instant>("scalars", "Instant"),
        mismatches::<ClientId>("scalars", "ClientId"),
        mismatches::<ClientContactInput>("models", "ClientContactInput"),
        mismatches::<AdjustAdvanceRequest>("models", "AdjustAdvanceRequest"),
        mismatches::<AssistantClientPayload>("models", "AssistantClientPayload"),
        mismatches::<AssistantBlock>("models", "AssistantBlock"),
        mismatches::<MedicalCertificateSchema>("models", "MedicalCertificateSchema"),
        mismatches::<AttendanceSessionSchema>("models", "AttendanceSessionSchema"),
        mismatches::<AuditLogItem>("models", "AuditLogItem"),
        mismatches::<ClientAppSessionSchema>("models", "ClientAppSessionSchema"),
        mismatches::<CreateScheduleWidgetRequest>("models", "CreateScheduleWidgetRequest"),
        mismatches::<DisplaySettings>("models", "DisplaySettings"),
    ]
    .concat();
    KNOWN_DIFFERENCES.iter().for_each(|known| {
        assert!(
            failures.iter().any(|failure| failure.contains(known)),
            "отличие {known} больше не воспроизводится: убрать из KNOWN_DIFFERENCES и README"
        );
    });
    let unexpected: Vec<_> = failures
        .iter()
        .filter(|failure| {
            !KNOWN_DIFFERENCES
                .iter()
                .any(|known| failure.contains(known))
        })
        .collect();
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}
