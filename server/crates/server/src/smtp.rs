//! SMTP-ящик почтового воркера — аналог `infra/mail/SmtpMailbox.kt` (Jakarta Mail): вход по логину и паролю,
//! STARTTLS, если сервер его предлагает (`mail.smtp.starttls.enable` без `required`), письмо — `multipart/alternative`
//! из текста и HTML в UTF-8, соединение на каждое письмо. Настройки, как в Kotlin, проверяются при отправке: негодный
//! `SMTP_HOST` или `SMTP_FROM_ADDRESS` — ошибка письма (повтор, затем `FAILED`), а не запуска сервера.

use std::time::Duration;

use athletica_core::errors::AppError;
use athletica_core::ids::OrgEmailId;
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

    /// Отправляет письмо [email] со стабильным `Message-ID` из [id]; любой сбой возвращает ошибку с причиной.
    async fn deliver(&self, id: OrgEmailId, email: &Email) -> anyhow::Result<()> {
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
            // Домен заголовка не зависит от настроек отправителя при рестарте.
            .message_id(Some(format!("<{id}@athleticacrm.ru>")));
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
    fn send<'a>(&'a self, id: OrgEmailId, email: &'a Email) -> MailFuture<'a> {
        Box::pin(async move { self.deliver(id, email).await.map_err(AppError::Internal) })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use athletica_core::lang::Lang;
    use athletica_core::testing::TestDb;
    use domain::mail::{enqueue, outbox, registration_email};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    use super::*;
    use crate::workers::mail::EmailDispatcher;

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

    /// Фейковый SMTP-сервер без TLS: читает письмо, принимает или отклоняет его по [accept] и возвращает диалог.
    async fn fake_server(listener: TcpListener, accept: bool) -> String {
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
                if accept {
                    b"250 queued\r\n"
                } else {
                    b"451 try again\r\n"
                }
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

    /// Содержимое `DATA` без заголовка времени и случайной границы MIME.
    fn normalized_message(log: &str) -> String {
        let (_, data) = log.split_once("\nDATA\n").unwrap();
        let (message, _) = data.split_once("\n.\n").unwrap();
        let (_, boundary) = message.split_once("boundary=\"").unwrap();
        let (boundary, _) = boundary.split_once('"').unwrap();
        message
            .lines()
            .filter(|line| !line.starts_with("Date: "))
            .collect::<Vec<_>>()
            .join("\n")
            .replace(boundary, "boundary")
    }

    #[tokio::test]
    async fn sends_alternative_letter_with_login_to_every_recipient() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(fake_server(listener, true));
        let id = OrgEmailId::generate();
        SmtpMailbox::new(config(port))
            .send(id, &email())
            .await
            .unwrap();
        let log = server.await.unwrap();
        // AUTH PLAIN: base64 от "\0e2e\0secret"
        assert!(log.contains("AUTH PLAIN AGUyZQBzZWNyZXQ="), "{log}");
        assert!(log.contains("MAIL FROM:<robot@e2e.test>"), "{log}");
        assert!(log.contains("RCPT TO:<a@example.com>"), "{log}");
        assert!(log.contains("RCPT TO:<b@example.com>"), "{log}");
        assert!(log.contains("From: AthleticaCRM <robot@e2e.test>"), "{log}");
        assert!(log.contains("Content-Type: multipart/alternative"), "{log}");
        assert!(
            log.contains(&format!("\nMessage-ID: <{id}@athleticacrm.ru>\n")),
            "{log}"
        );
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
    async fn retries_same_registration_letter_after_dispatcher_restart() {
        let db = TestDb::new().await.unwrap();
        let org_id = db.ctx().await.unwrap().org_id;
        let email = registration_email(
            "owner@example.com",
            "Ada",
            Lang::En,
            "https://app.example.com/confirm-email#token=test",
        );
        let id = {
            let mut conn = db.pool.acquire().await.unwrap();
            let id = enqueue(&mut conn, org_id, &email).await.unwrap();
            let claimed = outbox::claim_pending(&mut conn, 1, Duration::ZERO)
                .await
                .unwrap();
            assert_eq!(claimed[0].id, id);
            id
        };

        let mut messages = Vec::new();
        for attempt in 1..=5 {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = tokio::spawn(fake_server(listener, attempt == 5));
            let dispatcher = EmailDispatcher::new(Arc::new(SmtpMailbox::new(config(port))));
            assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 1);
            let log = tokio::time::timeout(Duration::from_secs(5), server)
                .await
                .unwrap()
                .unwrap();
            assert!(log.contains("\nRCPT TO:<owner@example.com>\n"), "{log}");
            assert!(
                log.contains(&format!("\nMessage-ID: <{id}@athleticacrm.ru>\n")),
                "{log}"
            );
            messages.push(normalized_message(&log));

            if attempt < 5 {
                sqlx::query("UPDATE org_emails SET next_attempt_at = now() WHERE id = $1")
                    .bind(id)
                    .execute(&db.pool)
                    .await
                    .unwrap();
            }
        }
        for retry in &messages[1..] {
            assert_eq!(&messages[0], retry);
        }
        let rows: Vec<(OrgEmailId, String, i32)> =
            sqlx::query_as("SELECT id, status, attempt_count FROM org_emails")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(rows, [(id, "SENT".into(), 5)]);
    }

    #[tokio::test]
    async fn unreachable_server_and_bad_address_are_errors() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let mailbox = SmtpMailbox::new(config(port));
        let id = OrgEmailId::generate();
        assert!(mailbox.send(id, &email()).await.is_err());
        let bad = Email {
            to: vec!["не адрес".into()],
            ..email()
        };
        assert!(mailbox.send(id, &bad).await.is_err());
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
            assert!(SmtpMailbox::new(bad).send(id, &email()).await.is_err());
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
        let err = mailbox
            .send(OrgEmailId::generate(), &email())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("не уложилась"), "{err}");
        server.abort();
    }
}
