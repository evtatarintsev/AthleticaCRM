//! SMTP-ящик почтового воркера — аналог `infra/mail/SmtpMailbox.kt` (Jakarta Mail): вход по логину и паролю,
//! STARTTLS, если сервер его предлагает (`mail.smtp.starttls.enable` без `required`), письмо — `multipart/alternative`
//! из текста и HTML в UTF-8, соединение на каждое письмо. Настройки, как в Kotlin, проверяются при отправке: негодный
//! `SMTP_HOST` или `SMTP_FROM_ADDRESS` — ошибка письма (повтор, затем `FAILED`), а не запуска сервера.

use std::time::Duration;

use athletica_core::errors::AppError;
use domain::mail::{Email, MailFuture, Mailbox};
use lettre::message::{Mailbox as Address, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::SmtpConfig;

/// Предел на отправку одного письма целиком. Таймаут lettre ограничивает только TCP-соединение, а Jakarta Mail
/// по умолчанию не ограничивает ничего: зависший сервер остановил бы воркер. Меньше аренды письма (10 минут).
const SEND_TIMEOUT: Duration = Duration::from_secs(120);

/// Отправка писем через SMTP-сервер из [`SmtpConfig`].
pub struct SmtpMailbox {
    /// Настройки сервера и отправителя.
    config: SmtpConfig,
    /// Предел на отправку одного письма — [`SEND_TIMEOUT`].
    send_timeout: Duration,
}

impl SmtpMailbox {
    /// Ящик по настройкам [config]; ни настройки, ни сервер здесь не проверяются.
    pub fn new(config: SmtpConfig) -> Self {
        Self {
            config,
            send_timeout: SEND_TIMEOUT,
        }
    }

    /// Отправляет письмо [email]; любой сбой — от разбора адреса до ответа сервера и таймаута — ошибка с текстом
    /// причины.
    async fn deliver(&self, email: &Email) -> anyhow::Result<()> {
        let config = &self.config;
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
            .port(config.port)
            .tls(Tls::Opportunistic(TlsParameters::new(config.host.clone())?))
            .credentials(Credentials::new(
                config.username.clone(),
                config.password.clone(),
            ))
            .build();
        let mut message = Message::builder()
            .from(Address::new(
                Some(config.from_name.clone()),
                config.from_address.parse()?,
            ))
            .subject(&email.subject)
            // `Date` lettre ставит сам, `Message-ID` — нет; Jakarta Mail ставит оба (`updateHeaders`)
            .message_id(None);
        for to in &email.to {
            message = message.to(to.parse()?);
        }
        let message = message.multipart(MultiPart::alternative_plain_html(
            email.text.clone(),
            email.html.clone(),
        ))?;
        tokio::time::timeout(self.send_timeout, transport.send(message))
            .await
            .map_err(|_| {
                anyhow::anyhow!("SMTP: отправка не уложилась в {:?}", self.send_timeout)
            })??;
        Ok(())
    }
}

impl Mailbox for SmtpMailbox {
    fn send<'a>(&'a self, email: &'a Email) -> MailFuture<'a> {
        Box::pin(async move { self.deliver(email).await.map_err(AppError::Internal) })
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;

    /// Настройки ящика на локальный порт [port].
    fn config(port: u16) -> SmtpConfig {
        SmtpConfig {
            host: "127.0.0.1".into(),
            port,
            username: "e2e".into(),
            password: "secret".into(),
            from_address: "robot@e2e.test".into(),
            from_name: "AthleticaCRM".into(),
        }
    }

    /// Письмо двум получателям.
    fn email() -> Email {
        Email {
            subject: "Доступ".into(),
            text: "Текст письма".into(),
            html: "<p>HTML письма</p>".into(),
            to: vec!["a@example.com".into(), "b@example.com".into()],
        }
    }

    /// Фейковый SMTP-сервер без TLS на одно соединение: отвечает успехом и возвращает принятый диалог.
    async fn fake_server(listener: TcpListener) -> String {
        let (stream, _) = listener.accept().await.unwrap();
        let (read, mut write) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let mut log = String::new();
        write.write_all(b"220 fake\r\n").await.unwrap();
        let mut in_data = false;
        while let Some(line) = lines.next_line().await.unwrap() {
            log.push_str(&line);
            log.push('\n');
            let reply: &[u8] = if in_data {
                if line != "." {
                    continue;
                }
                in_data = false;
                b"250 queued\r\n"
            } else if line.starts_with("EHLO") {
                b"250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
            } else if line.starts_with("AUTH") {
                b"235 ok\r\n"
            } else if line == "DATA" {
                in_data = true;
                b"354 go\r\n"
            } else if line == "QUIT" {
                write.write_all(b"221 bye\r\n").await.unwrap();
                break;
            } else {
                b"250 ok\r\n"
            };
            write.write_all(reply).await.unwrap();
        }
        log
    }

    #[tokio::test]
    async fn sends_alternative_letter_with_login_to_every_recipient() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(fake_server(listener));
        SmtpMailbox::new(config(port)).send(&email()).await.unwrap();
        let log = server.await.unwrap();
        // AUTH PLAIN: base64 от "\0e2e\0secret"
        assert!(log.contains("AUTH PLAIN AGUyZQBzZWNyZXQ="), "{log}");
        assert!(log.contains("MAIL FROM:<robot@e2e.test>"), "{log}");
        assert!(log.contains("RCPT TO:<a@example.com>"), "{log}");
        assert!(log.contains("RCPT TO:<b@example.com>"), "{log}");
        assert!(log.contains("From: AthleticaCRM <robot@e2e.test>"), "{log}");
        assert!(log.contains("Content-Type: multipart/alternative"), "{log}");
        assert!(log.contains("Message-ID: <"), "{log}");
        assert!(log.contains("Date: "), "{log}");
        assert!(
            log.contains("Content-Type: text/plain; charset=utf-8"),
            "{log}"
        );
        assert!(
            log.contains("Content-Type: text/html; charset=utf-8"),
            "{log}"
        );
    }

    #[tokio::test]
    async fn unreachable_server_and_bad_address_are_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let mailbox = SmtpMailbox::new(config(port));
        assert!(mailbox.send(&email()).await.is_err());
        let bad = Email {
            to: vec!["не адрес".into()],
            ..email()
        };
        assert!(mailbox.send(&bad).await.is_err());
        for bad in [
            SmtpConfig {
                from_address: "не адрес".into(),
                ..config(port)
            },
            SmtpConfig {
                host: String::new(),
                ..config(port)
            },
        ] {
            assert!(SmtpMailbox::new(bad).send(&email()).await.is_err());
        }
    }

    #[tokio::test]
    async fn stalled_server_is_cut_by_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let mailbox = SmtpMailbox {
            send_timeout: Duration::from_millis(200),
            ..SmtpMailbox::new(config(port))
        };
        let err = mailbox.send(&email()).await.unwrap_err();
        assert!(err.to_string().contains("не уложилась"), "{err}");
        server.abort();
    }
}
