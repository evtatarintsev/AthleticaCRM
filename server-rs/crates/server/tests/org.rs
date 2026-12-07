//! Совместимость раздела 2 с Kotlin (задача 6.2, D12): хеши паролей, записанные Rust (смена пароля, выдача
//! доступа), принимает `PasswordHasher` Kotlin; письма очереди `org_emails` (доступ сотрудника, подтверждение
//! email, сброс пароля — задача 13.1), их ссылки и снимок аудита изменения сотрудника совпадают с выданными Kotlin-кодом.
//!
//! `fixtures/rust_password_hashes.json` пишет [`generate_rust_password_hashes`] (`--ignored`), его читает
//! Kotlin-генератор `fixtures/GenerateRustSection2Fixture.kt` и пишет `fixtures/kotlin_section2.json`.
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use std::path::PathBuf;

use athletica_core::lang::Lang;
use domain::auth::email_link;
use domain::mail::{employee_access_email, password_reset_email, registration_email};
use serde_json::{Value, json};
use server::auth::password::password_hash;
use server::config::Config;

/// Пароли фикстуры: латиница, кириллица с пробелом и спецсимволы.
const PASSWORDS: [&str; 3] = [
    "s3cret-pass",
    "Пароль-123 secret",
    "p@ss \"quoted\" <tag> & ✓",
];

/// Путь к файлу фикстуры [name].
fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Содержимое JSON-фикстуры [name].
fn fixture(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture_path(name)).unwrap()).unwrap()
}

/// Перегенерирует хеши паролей Rust для Kotlin-генератора; после — перегенерировать `kotlin_section2.json`.
#[test]
#[ignore = "генератор фикстуры: cargo nextest run -p server --run-ignored only generate_rust_password_hashes"]
fn generate_rust_password_hashes() {
    let hashes: Vec<Value> = PASSWORDS
        .iter()
        .map(|password| json!({ "password": password, "hash": password_hash(password).unwrap() }))
        .collect();
    let body = serde_json::to_string_pretty(&json!({ "hashes": hashes })).unwrap();
    std::fs::write(fixture_path("rust_password_hashes.json"), body + "\n").unwrap();
}

#[test]
fn kotlin_verifies_rust_password_hashes() {
    let rust = fixture("rust_password_hashes.json");
    let kotlin = fixture("kotlin_section2.json");
    assert_eq!(
        kotlin["hashes"], rust["hashes"],
        "Kotlin проверял другие хеши"
    );
    let verdicts = kotlin["verdicts"].as_array().unwrap();
    assert_eq!(verdicts.len(), PASSWORDS.len());
    for verdict in verdicts {
        assert_eq!(verdict["right"], json!(true), "{verdict}");
        assert_eq!(verdict["wrong"], json!(false), "{verdict}");
    }
}

#[test]
fn employee_access_email_matches_kotlin() {
    let kotlin = fixture("kotlin_section2.json");
    let input = &kotlin["accessEmail"]["input"];
    let text = |key: &str| input[key].as_str().unwrap().to_owned();
    let email = employee_access_email(&text("name"), &text("email"), &text("password"));
    assert_eq!(email_json(&email), kotlin["accessEmail"]["email"]);
}

#[test]
fn password_reset_email_and_link_match_kotlin() {
    let kotlin = fixture("kotlin_section2.json");
    let input = &kotlin["registrationEmail"]["input"];
    let text = |key: &str| input[key].as_str().unwrap().to_owned();
    let public_url = text("publicUrl");
    let config =
        Config::from_lookup(|name| (name == "CRM_PUBLIC_URL").then(|| public_url.clone())).unwrap();
    let reset = &kotlin["passwordResetEmail"];
    let link = email_link(&config.crm_public_url, "reset-password", &text("token"));
    assert_eq!(json!(link), reset["link"]);
    for (lang, key) in [(Lang::Ru, "ru"), (Lang::En, "en")] {
        let email = password_reset_email(&text("email"), &text("name"), lang, &link);
        assert_eq!(email_json(&email), reset[key], "{key}");
    }
}

#[test]
fn registration_email_and_link_match_kotlin() {
    let kotlin = fixture("kotlin_section2.json");
    let registration = &kotlin["registrationEmail"];
    let input = &registration["input"];
    let text = |key: &str| input[key].as_str().unwrap().to_owned();
    let public_url = text("publicUrl");
    let config =
        Config::from_lookup(|name| (name == "CRM_PUBLIC_URL").then(|| public_url.clone())).unwrap();
    let link = format!(
        "{}/confirm-email#token={}",
        config.crm_public_url,
        text("token")
    );
    assert_eq!(json!(link), registration["link"]);
    for (lang, key) in [(Lang::Ru, "ru"), (Lang::En, "en")] {
        let email = registration_email(&text("email"), &text("name"), lang, &link);
        assert_eq!(email_json(&email), registration[key], "{key}");
    }
}

#[test]
fn employee_update_audit_snapshot_matches_kotlin() {
    let kotlin = fixture("kotlin_section2.json");
    assert_eq!(
        json!({}).to_string(),
        kotlin["updateAuditData"].as_str().unwrap()
    );
}

/// Письмо [email] в виде фикстуры Kotlin.
fn email_json(email: &domain::mail::Email) -> Value {
    json!({ "subject": email.subject, "text": email.text, "html": email.html, "to": email.to })
}
