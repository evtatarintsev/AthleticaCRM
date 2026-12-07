//! Исходящие письма организации — аналог `DbOrgEmails.schedule` (очередь `org_emails`) и шаблонов
//! `SystemEmailTemplate.kt`; отправку из очереди ([`outbox`]) делает воркер — пока Kotlin, Rust-воркер
//! (`server::workers`) включается при переключении (design.md, D12). Формат строки очереди закрепляет тест
//! на письмах, выданных Kotlin (`server/tests/fixtures/kotlin_section2.json`).

use std::future::Future;
use std::pin::Pin;

use athletica_core::errors::AppError;
use athletica_core::ids::{OrgEmailId, OrgId};
use athletica_core::lang::Lang;
use i18n::auth::{
    PASSWORD_RESET_ACTION, PASSWORD_RESET_EMAIL_BODY, PASSWORD_RESET_EMAIL_FOOTER,
    PASSWORD_RESET_EMAIL_TITLE, PASSWORD_RESET_EXPIRY,
};
use i18n::org::{
    CONFIRM_EMAIL_ACTION, EMAIL_CONFIRMATION_EXPIRY, REGISTRATION_EMAIL_BODY,
    REGISTRATION_EMAIL_FOOTER, REGISTRATION_EMAIL_TITLE, email_greeting,
};
use sqlx::PgConnection;

pub mod outbox;

/// Результат отправки письма: трейт используется как `dyn`, поэтому future — в коробке.
pub type MailFuture<'a> = Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;

/// Почтовый ящик отправителя (`Mailbox`); реализация SMTP — `server::smtp`. Любая ошибка отправки
/// считается временной: воркер повторяет письмо, пока не исчерпает попытки.
pub trait Mailbox: Send + Sync {
    /// Отправляет письмо [email].
    fn send<'a>(&'a self, email: &'a Email) -> MailFuture<'a>;
}

/// Письмо: тема, текст, HTML и адреса.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    /// Тема.
    pub subject: String,
    /// Текстовая версия.
    pub text: String,
    /// HTML-версия.
    pub html: String,
    /// Адреса получателей.
    pub to: Vec<String>,
}

impl Email {
    /// Ставит письмо в очередь отправки от имени организации [org_id].
    pub async fn schedule(&self, tx: &mut PgConnection, org_id: OrgId) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO org_emails (id, org_id, to_addresses, subject, text_body, html_body)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(OrgEmailId::generate())
        .bind(org_id)
        .bind(&self.to)
        .bind(&self.subject)
        .bind(&self.text)
        .bind(&self.html)
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// Кнопка-ссылка системного письма.
struct EmailAction<'a> {
    /// Подпись кнопки.
    label: &'a str,
    /// Адрес ссылки.
    url: &'a str,
}

/// Системное письмо в общем оформлении — `systemEmail`: заголовок [title], приветствие [greeting], абзацы
/// [paragraphs], кнопка [action] и подвал [footer]; текстовая версия — те же части через пустую строку.
/// Параметры — как у Kotlin `systemEmail`.
#[allow(clippy::too_many_arguments)]
fn system_email(
    to: &str,
    lang: Lang,
    subject: &str,
    title: &str,
    greeting: Option<&str>,
    paragraphs: &[&str],
    action: Option<EmailAction<'_>>,
    footer: &str,
) -> Email {
    let action_text = action
        .as_ref()
        .map(|action| format!("{}: {}", action.label, action.url));
    let text = [Some(title), greeting]
        .into_iter()
        .chain(paragraphs.iter().map(|p| Some(*p)))
        .chain([action_text.as_deref(), Some(footer)])
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n");
    let greeting_html = greeting
        .map(|greeting| format!("<p>{}</p>", html(greeting)))
        .unwrap_or_default();
    let paragraphs_html: String = paragraphs
        .iter()
        .map(|p| format!("<p>{}</p>", html(p)))
        .collect();
    let action_html = action.map(|EmailAction { label, url }| {
        let url = html(url);
        format!(
            "<p><a href=\"{url}\" style=\"display:inline-block;max-width:100%;box-sizing:border-box;padding:12px 20px;background:#176b55;color:#ffffff;border-radius:6px;text-decoration:none\">{}</a></p><p><a href=\"{url}\" style=\"color:#176b55;word-break:break-all\">{url}</a></p>",
            html(label)
        )
    }).unwrap_or_default();
    let html = [
        format!(
            "<!doctype html><html lang=\"{}\"><head><meta charset=\"UTF-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head>",
            lang.code()
        ),
        "<body style=\"margin:0;background:#f4f6f8;color:#182230;font-family:Arial,sans-serif;line-height:1.6\">".to_owned(),
        "<div style=\"max-width:560px;margin:24px auto;padding:24px;background:#ffffff;overflow-wrap:anywhere;word-break:break-word\">".to_owned(),
        format!(
            "<p style=\"font-size:20px;font-weight:bold;color:#176b55\">AthleticaCRM</p><h1 style=\"font-size:24px\">{}</h1>",
            html(title)
        ),
        greeting_html,
        paragraphs_html,
        action_html,
        format!(
            "<hr style=\"border:0;border-top:1px solid #e1e5ea\"><p style=\"font-size:13px;color:#52606d\">{}</p>",
            html(footer)
        ),
        "</div></body></html>".to_owned(),
    ]
    .join("\n");
    Email {
        subject: subject.to_owned(),
        text,
        html,
        to: vec![to.to_owned()],
    }
}

/// Экранирование HTML, как `String.html()` Kotlin.
fn html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Письмо подтверждения email [to] пользователю [name] со ссылкой [link] на языке [lang] — `registrationEmail`.
pub fn registration_email(to: &str, name: &str, lang: Lang, link: &str) -> Email {
    let title = REGISTRATION_EMAIL_TITLE.get(lang);
    system_email(
        to,
        lang,
        title,
        title,
        Some(&email_greeting(lang, name)),
        &[
            REGISTRATION_EMAIL_BODY.get(lang),
            EMAIL_CONFIRMATION_EXPIRY.get(lang),
        ],
        Some(EmailAction {
            label: CONFIRM_EMAIL_ACTION.get(lang),
            url: link,
        }),
        REGISTRATION_EMAIL_FOOTER.get(lang),
    )
}

/// Письмо со ссылкой сброса пароля [link] на [to] пользователю [name] на языке [lang] — `passwordResetEmail`.
pub fn password_reset_email(to: &str, name: &str, lang: Lang, link: &str) -> Email {
    let title = PASSWORD_RESET_EMAIL_TITLE.get(lang);
    system_email(
        to,
        lang,
        title,
        title,
        Some(&email_greeting(lang, name)),
        &[
            PASSWORD_RESET_EMAIL_BODY.get(lang),
            PASSWORD_RESET_EXPIRY.get(lang),
        ],
        Some(EmailAction {
            label: PASSWORD_RESET_ACTION.get(lang),
            url: link,
        }),
        PASSWORD_RESET_EMAIL_FOOTER.get(lang),
    )
}

/// Письмо сотруднику [name] с логином [email] и паролем [password] — `EmailEmployee.invite` (только русское).
pub fn employee_access_email(name: &str, email: &str, password: &str) -> Email {
    Email {
        subject: "Доступ в AthleticaCRM".to_owned(),
        text: format!(
            "Здравствуйте, {name}!\n\nАдминистратор предоставил вам доступ в AthleticaCRM.\n\nЛогин: {email}\nПароль: {password}\n\nПосле входа вы можете сменить пароль в настройках профиля."
        ),
        html: format!(
            "<p>Здравствуйте, <b>{name}</b>!</p>\n<p>Администратор предоставил вам доступ в AthleticaCRM.</p>\n<p><b>Логин:</b> {email}<br>\n<b>Пароль:</b> {password}</p>\n<p>После входа вы можете сменить пароль в настройках профиля.</p>"
        ),
        to: vec![email.to_owned()],
    }
}
