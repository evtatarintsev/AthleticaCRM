//! Попытки подтверждения входа в кабинет — коды в Telegram и звонки (`ClientAppCodes`/`DbClientAppCodes`) и порты
//! провайдеров (`domain/clientapp/codes`: `VerificationCodeSender`, `CallCheck`). Строка `client_app_codes` пишется
//! на каждый запуск, для любого номера: по строкам считаются лимиты частоты, общие для кодов и звонков, поэтому
//! посторонний номер ограничен так же, как приглашённый. Моменты — аргумент `now` (системное время, как у Kotlin).

use std::future::Future;
use std::pin::Pin;

use athletica_core::errors::AppError;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::auth::one_time_token_hash;
use crate::client_contacts::PhoneDigits;

/// Срок действия кода и проверки звонком.
pub const CODE_TTL: SignedDuration = SignedDuration::from_mins(5);
/// Минимальный промежуток между кодами на номер.
const CODE_INTERVAL: SignedDuration = SignedDuration::from_secs(60);
/// Не больше стольких кодов на номер за час.
const CODES_PER_HOUR: usize = 5;
/// Не больше стольких кодов на номер за сутки.
const CODES_PER_DAY: usize = 10;
/// Столько неверных попыток гасят код.
const MAX_ATTEMPTS: i32 = 5;
/// Сутки — окно лимита.
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Час — окно лимита.
const HOUR: SignedDuration = SignedDuration::from_hours(1);

/// Одноразовый код входа в кабинет: ровно 6 цифр. Значение не выводится в `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct VerificationCode(String);

impl VerificationCode {
    /// Новый случайный код из криптостойкого генератора, равномерно по 000000–999999.
    pub fn random() -> Self {
        use argon2::password_hash::rand_core::{OsRng, RngCore};
        // остаток от u32 без смещения: значения от 4 294 000 000 отбрасываются
        let value = loop {
            let candidate = OsRng.next_u32();
            if candidate < 4_294_000_000 {
                break candidate % 1_000_000;
            }
        };
        Self(format!("{value:06}"))
    }

    /// Код из [raw]; не 6 цифр — `INVALID_VERIFICATION_CODE` (по-русски при любом языке, как в Kotlin).
    pub fn parse(raw: &str) -> Result<Self, AppError> {
        athletica_core::ensure!(
            raw.len() == 6 && raw.bytes().all(|b| b.is_ascii_digit()),
            "INVALID_VERIFICATION_CODE",
            "Код должен состоять из 6 цифр"
        );
        Ok(Self(raw.to_owned()))
    }

    /// Цифры кода.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for VerificationCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VerificationCode(***)")
    }
}

/// Способ подтверждения входа: код в Telegram или звонок.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeChannel {
    /// Код в Telegram.
    Telegram,
    /// Входящий звонок.
    Call,
}

impl CodeChannel {
    /// Значение колонки `channel`.
    fn as_str(self) -> &'static str {
        match self {
            Self::Telegram => "TELEGRAM",
            Self::Call => "CALL",
        }
    }
}

/// Исход отправки кода или запуска звонка, как он хранится в `client_app_codes.outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeOutcome {
    /// Код отправлен или звонок запущен.
    Sent,
    /// Платить некому: код не отправлялся.
    NoPayer,
    /// На номер доставить нельзя.
    Undeliverable,
    /// Провайдер ответил ошибкой или не ответил.
    ProviderError,
}

impl CodeOutcome {
    /// Значение колонки `outcome`.
    fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "SENT",
            Self::NoPayer => "NO_PAYER",
            Self::Undeliverable => "UNDELIVERABLE",
            Self::ProviderError => "PROVIDER_ERROR",
        }
    }
}

/// Исход выпуска кода.
#[derive(Debug)]
pub enum CodeIssue {
    /// Код [code] выпущен, его строка — [id].
    Issued {
        /// Строка кода.
        id: Uuid,
        /// Код для доставки.
        code: VerificationCode,
        /// Через сколько можно запросить следующий код.
        retry_after: SignedDuration,
    },
    /// Лимит частоты: код не выпущен.
    RateLimited {
        /// Через сколько можно запросить следующий код.
        retry_after: SignedDuration,
    },
}

impl CodeIssue {
    /// Через сколько можно запросить следующий код.
    pub fn retry_after(&self) -> SignedDuration {
        match self {
            Self::Issued { retry_after, .. } | Self::RateLimited { retry_after } => *retry_after,
        }
    }
}

/// Исход заведения попытки входа звонком.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallIssue {
    /// Попытка заведена, её строка — [id].
    Issued {
        /// Строка попытки.
        id: Uuid,
        /// Через сколько можно запросить следующий код или звонок.
        retry_after: SignedDuration,
    },
    /// Лимит частоты: звонок не запускается.
    RateLimited {
        /// Через сколько можно запросить следующий код или звонок.
        retry_after: SignedDuration,
    },
}

/// Попытка входа звонком.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallAttempt {
    /// Идентификатор строки.
    pub id: Uuid,
    /// Идентификатор проверки провайдера; `None` — звонок не запустился.
    pub check_id: Option<String>,
    /// Момент, после которого проверка не действует.
    pub expires_at: Timestamp,
    /// Момент входа по звонку; `None` — вход не выполнялся.
    pub used_at: Option<Timestamp>,
    /// Момент подтверждения звонка провайдером; `None` — звонка ещё не было.
    pub confirmed_at: Option<Timestamp>,
    /// Момент последнего запроса статуса у провайдера; `None` — не запрашивался.
    pub status_checked_at: Option<Timestamp>,
}

impl CallAttempt {
    /// Действует ли звонок в момент [now]: запущен, не истёк и не погашен.
    pub fn active(&self, now: Timestamp) -> bool {
        self.check_id.is_some() && self.used_at.is_none() && self.expires_at > now
    }
}

/// Исход проверки кода.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// Код верный; погашен, если проверка запрашивала погашение.
    Accepted,
    /// Код неверный, попытка засчитана.
    Wrong,
    /// Кода нет, он истёк, погашен или попытки кончились — нужен новый код.
    Expired,
}

/// Хэш кода [code] строки [id], как он хранится в `client_app_codes.code_hash`: SHA-256 от `id` и кода подряд.
pub fn code_hash(id: Uuid, code: &VerificationCode) -> String {
    one_time_token_hash(&format!("{id}{}", code.0))
}

/// Момент, с которого номеру можно выпустить следующий код, по моментам выпуска [issued_desc] за последние сутки
/// (от нового к старому): 60 с после последнего, не больше 5 в час и 10 в сутки. `None` — ограничений нет.
pub fn next_code_allowed_at(issued_desc: &[Timestamp]) -> Option<Timestamp> {
    [
        issued_desc.first().map(|it| *it + CODE_INTERVAL),
        issued_desc.get(CODES_PER_HOUR - 1).map(|it| *it + HOUR),
        issued_desc.get(CODES_PER_DAY - 1).map(|it| *it + DAY),
    ]
    .into_iter()
    .flatten()
    .max()
}

/// Выпускает код в Telegram на [phone] в момент [now], если лимиты частоты позволяют.
pub async fn issue(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
    now: Timestamp,
) -> Result<CodeIssue, AppError> {
    let code = VerificationCode::random();
    let issued = attempt(tx, phone, now, CodeChannel::Telegram, |id| {
        Some(code_hash(id, &code))
    })
    .await?;
    Ok(match issued {
        CallIssue::Issued { id, retry_after } => CodeIssue::Issued {
            id,
            code,
            retry_after,
        },
        CallIssue::RateLimited { retry_after } => CodeIssue::RateLimited { retry_after },
    })
}

/// Заводит попытку входа звонком на [phone] в момент [now], если лимиты частоты позволяют; звонок запускает
/// вызывающий.
pub async fn issue_call(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
    now: Timestamp,
) -> Result<CallIssue, AppError> {
    attempt(tx, phone, now, CodeChannel::Call, |_| None).await
}

/// Заводит попытку способа [channel] на [phone] в момент [now] под лимитами частоты, общими для всех способов;
/// [hash] даёт хэш кода по идентификатору строки (`None` — у способа нет кода). Попытки одного номера
/// сериализуются `pg_advisory_xact_lock`.
async fn attempt(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
    now: Timestamp,
    channel: CodeChannel,
    hash: impl FnOnce(Uuid) -> Option<String>,
) -> Result<CallIssue, AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(phone.as_str())
        .execute(&mut *tx)
        .await?;
    let issued: Vec<jiff_sqlx::Timestamp> = sqlx::query_scalar(
        "SELECT created_at FROM client_app_codes
         WHERE phone_digits = $1 AND created_at > $2
         ORDER BY created_at DESC LIMIT 10",
    )
    .bind(phone.as_str())
    .bind((now - DAY).to_sqlx())
    .fetch_all(&mut *tx)
    .await?;
    let issued: Vec<Timestamp> = issued.into_iter().map(|it| it.to_jiff()).collect();
    if let Some(allowed_at) = next_code_allowed_at(&issued).filter(|it| *it > now) {
        return Ok(CallIssue::RateLimited {
            retry_after: allowed_at.duration_since(now),
        });
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO client_app_codes (id, phone_digits, code_hash, created_at, expires_at, channel, outcome)
         VALUES ($1, $2, $3, $4, $5, $6, 'PENDING')",
    )
    .bind(id)
    .bind(phone.as_str())
    .bind(hash(id))
    .bind(now.to_sqlx())
    .bind((now + CODE_TTL).to_sqlx())
    .bind(channel.as_str())
    .execute(tx)
    .await?;
    let with_new: Vec<Timestamp> = std::iter::once(now).chain(issued).collect();
    let retry_at = next_code_allowed_at(&with_new).unwrap_or(now);
    Ok(CallIssue::Issued {
        id,
        retry_after: retry_at.duration_since(now),
    })
}

/// Проверяет [code] против последнего кода номера [phone] в момент [now] под блокировкой его строки: неверный код
/// тратит попытку, верный гасит код только при [consume_accepted], поэтому транзакцию надо зафиксировать при любом
/// исходе. До принятия условий верный код проверяется без погашения.
pub async fn check(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
    code: &VerificationCode,
    now: Timestamp,
    consume_accepted: bool,
) -> Result<CodeCheck, AppError> {
    let latest: Option<(
        Uuid,
        String,
        jiff_sqlx::Timestamp,
        i32,
        Option<jiff_sqlx::Timestamp>,
    )> = sqlx::query_as(
        "SELECT id, code_hash, expires_at, attempts, used_at FROM client_app_codes
         WHERE phone_digits = $1 AND code_hash IS NOT NULL
         ORDER BY created_at DESC, id DESC LIMIT 1 FOR UPDATE",
    )
    .bind(phone.as_str())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, hash, expires_at, attempts, used_at)) = latest else {
        return Ok(CodeCheck::Expired);
    };
    if used_at.is_some() || expires_at.to_jiff() <= now || attempts >= MAX_ATTEMPTS {
        return Ok(CodeCheck::Expired);
    }
    if hash != code_hash(id, code) {
        sqlx::query("UPDATE client_app_codes SET attempts = attempts + 1 WHERE id = $1")
            .bind(id)
            .execute(tx)
            .await?;
        return Ok(CodeCheck::Wrong);
    }
    if consume_accepted {
        sqlx::query("UPDATE client_app_codes SET used_at = $2 WHERE id = $1")
            .bind(id)
            .bind(now.to_sqlx())
            .execute(tx)
            .await?;
    }
    Ok(CodeCheck::Accepted)
}

/// Записывает исход отправки [outcome] попытки [id]; [reason] — причина ошибки провайдера.
pub async fn record_outcome(
    tx: &mut PgConnection,
    id: Uuid,
    outcome: CodeOutcome,
    reason: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE client_app_codes SET outcome = $2, failure_reason = $3 WHERE id = $1")
        .bind(id)
        .bind(outcome.as_str())
        .bind(reason)
        .execute(tx)
        .await?;
    Ok(())
}

/// Запоминает, что звонок попытки [id] запущен проверкой [check_id] провайдера и выдан с секретом [secret]: исход
/// «отправлено», в базе — только хэш секрета.
pub async fn call_started(
    tx: &mut PgConnection,
    id: Uuid,
    check_id: &str,
    secret: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE client_app_codes SET outcome = 'SENT', check_id = $2, call_secret_hash = $3 WHERE id = $1",
    )
    .bind(id)
    .bind(check_id)
    .bind(one_time_token_hash(secret))
    .execute(tx)
    .await?;
    Ok(())
}

/// Колонки попытки входа звонком.
const CALL_COLUMNS: &str = "id, check_id, expires_at, used_at, confirmed_at, status_checked_at";

/// Строка попытки входа звонком.
type CallRow = (
    Uuid,
    Option<String>,
    jiff_sqlx::Timestamp,
    Option<jiff_sqlx::Timestamp>,
    Option<jiff_sqlx::Timestamp>,
    Option<jiff_sqlx::Timestamp>,
);

/// Попытка входа звонком из строки [`CALL_COLUMNS`].
fn call_attempt(row: CallRow) -> CallAttempt {
    let (id, check_id, expires_at, used_at, confirmed_at, status_checked_at) = row;
    CallAttempt {
        id,
        check_id,
        expires_at: expires_at.to_jiff(),
        used_at: used_at.map(|it| it.to_jiff()),
        confirmed_at: confirmed_at.map(|it| it.to_jiff()),
        status_checked_at: status_checked_at.map(|it| it.to_jiff()),
    }
}

/// Попытка входа звонком номера [phone], выданная с секретом [secret], без блокировки; `None` — такой попытки у
/// номера нет (секрет чужой, выдуманный или звонок не запускался).
pub async fn call_by_secret(
    conn: &mut PgConnection,
    phone: &PhoneDigits,
    secret: &str,
) -> Result<Option<CallAttempt>, AppError> {
    let row: Option<CallRow> = sqlx::query_as(&format!(
        "SELECT {CALL_COLUMNS} FROM client_app_codes
         WHERE phone_digits = $1 AND channel = 'CALL' AND call_secret_hash = $2"
    ))
    .bind(phone.as_str())
    .bind(one_time_token_hash(secret))
    .fetch_optional(conn)
    .await?;
    Ok(row.map(call_attempt))
}

/// Попытка входа звонком [id] под блокировкой строки до конца транзакции.
pub async fn locked_call(tx: &mut PgConnection, id: Uuid) -> Result<Option<CallAttempt>, AppError> {
    let row: Option<CallRow> = sqlx::query_as(&format!(
        "SELECT {CALL_COLUMNS} FROM client_app_codes WHERE id = $1 AND channel = 'CALL' FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(tx)
    .await?;
    Ok(row.map(call_attempt))
}

/// Запоминает момент [now] последнего запроса статуса звонка [id] у провайдера.
pub async fn call_status_checked(
    tx: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query("UPDATE client_app_codes SET status_checked_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now.to_sqlx())
        .execute(tx)
        .await?;
    Ok(())
}

/// Запоминает, что звонок [id] подтверждён провайдером в момент [now].
pub async fn call_confirmed(
    tx: &mut PgConnection,
    id: Uuid,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE client_app_codes SET confirmed_at = $2, status_checked_at = $2
         WHERE id = $1 AND confirmed_at IS NULL",
    )
    .bind(id)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}

/// Гасит звонок [id]: по нему выполнен вход в момент [now].
pub async fn call_used(tx: &mut PgConnection, id: Uuid, now: Timestamp) -> Result<(), AppError> {
    sqlx::query("UPDATE client_app_codes SET used_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now.to_sqlx())
        .execute(tx)
        .await?;
    Ok(())
}

/// Будущее порта провайдера.
pub type ProviderFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Неудача доставки кода. Не бизнес-ошибка: клиенту не показывается, пишется в строку кода.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeDeliveryError {
    /// На номер код не доставить: у номера нет Telegram.
    Undeliverable,
    /// Провайдер окончательно отказал; причина — для журнала, без номера и кода.
    Failed(String),
}

/// Порт доставки кода входа в Telegram с аккаунта платформы (`VerificationCodeSender`). Обращается к внешним
/// сервисам, поэтому вызывается вне транзакции; плательщика выбирает и исход записывает [`super::sign_in::deliver`].
pub trait VerificationCodeSender: Send + Sync {
    /// Отправляет [code] на [phone].
    fn send<'a>(
        &'a self,
        phone: &'a PhoneDigits,
        code: &'a VerificationCode,
    ) -> ProviderFuture<'a, Result<(), CodeDeliveryError>>;
}

/// Исход запуска проверки звонком.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallCheckStart {
    /// Проверка запущена.
    Started {
        /// Идентификатор проверки у провайдера.
        check_id: String,
        /// Куда звонить: цифры с кодом страны.
        call_phone: String,
        /// Тот же номер ссылкой от провайдера.
        call_phone_html: Option<String>,
    },
    /// Проверка не запущена; причина — для журнала и строки попытки.
    Failed(String),
}

/// Статус проверки звонком.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallCheckStatus {
    /// Звонка с проверяемого номера ещё не было.
    Pending,
    /// Звонок состоялся: номер подтверждён.
    Confirmed,
    /// Проверка истекла без звонка.
    Expired,
    /// Провайдер не дал статуса; причина — для журнала. Не подтверждение.
    Failed(String),
}

/// Подтверждение номера входящим звонком (`CallCheck`): человек звонит с проверяемого номера на выданный номер.
/// Обращается к внешнему сервису, поэтому вызывается вне транзакции.
pub trait CallCheck: Send + Sync {
    /// Запускает проверку номера [phone]; [ip] — IP человека, чтобы в роуминге выдали обычный номер, а не 8-800.
    fn start<'a>(
        &'a self,
        phone: &'a PhoneDigits,
        ip: Option<&'a str>,
    ) -> ProviderFuture<'a, CallCheckStart>;

    /// Статус проверки [check_id].
    fn status<'a>(&'a self, check_id: &'a str) -> ProviderFuture<'a, CallCheckStatus>;
}

/// Причина отказа в проверке номера не из России.
pub const CALL_REGION_NOT_SUPPORTED: &str = "REGION_NOT_SUPPORTED";

/// Можно ли подтвердить номер [phone] звонком: только российские номера — +7, кроме +76 и +77 (Казахстан).
pub fn call_check_supported(phone: &PhoneDigits) -> bool {
    let digits = phone.as_str().as_bytes();
    digits.len() == 11 && digits[0] == b'7' && digits[1] != b'6' && digits[1] != b'7'
}

/// Последние 4 цифры номера [phone] — для журнала.
pub fn phone_tail(phone: &PhoneDigits) -> &str {
    let digits = phone.as_str();
    &digits[digits.len().saturating_sub(4)..]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "тесты")]

    use athletica_core::testing::TestDb;

    use super::*;

    /// «Сейчас» тестов.
    const T0: Timestamp = Timestamp::constant(1_900_000_000, 0);

    fn digits(raw: &str) -> PhoneDigits {
        PhoneDigits::from(raw).unwrap()
    }

    async fn issued(db: &TestDb, phone: &str, at: Timestamp) -> CodeIssue {
        let mut tx = db.pool.begin().await.unwrap();
        let issue = issue(&mut tx, &digits(phone), at).await.unwrap();
        tx.commit().await.unwrap();
        issue
    }

    async fn checked(
        db: &TestDb,
        phone: &str,
        code: &VerificationCode,
        at: Timestamp,
    ) -> CodeCheck {
        let mut tx = db.pool.begin().await.unwrap();
        let result = check(&mut tx, &digits(phone), code, at, true)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        result
    }

    fn code_of(issue: CodeIssue) -> (Uuid, VerificationCode) {
        match issue {
            CodeIssue::Issued { id, code, .. } => (id, code),
            CodeIssue::RateLimited { .. } => panic!("лимит частоты"),
        }
    }

    fn secs(n: i64) -> SignedDuration {
        SignedDuration::from_secs(n)
    }

    /// Другой код той же длины, что [code].
    fn wrong(code: &VerificationCode) -> VerificationCode {
        VerificationCode::parse(if code.as_str() == "000000" {
            "111111"
        } else {
            "000000"
        })
        .unwrap()
    }

    #[test]
    fn limits_follow_issue_history() {
        assert_eq!(next_code_allowed_at(&[]), None);
        let hour: Vec<Timestamp> = (0..5).map(|i| T0 - secs(600 * i)).collect();
        assert_eq!(next_code_allowed_at(&hour), Some(T0 - secs(2400) + HOUR));
        let day: Vec<Timestamp> = (0..10).map(|i| T0 - secs(3600 * i)).collect();
        assert_eq!(next_code_allowed_at(&day), Some(T0 - secs(32_400) + DAY));
    }

    #[test]
    fn codes_are_six_digits_and_hidden_in_debug() {
        let code = VerificationCode::random();
        assert_eq!(code.as_str().len(), 6);
        assert!(code.as_str().bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(format!("{code:?}"), "VerificationCode(***)");
        for bad in ["12345", "1234567", "12a456", "１２３４５６"] {
            assert_eq!(
                VerificationCode::parse(bad).unwrap_err().code(),
                "INVALID_VERIFICATION_CODE"
            );
        }
        assert!(call_check_supported(&digits("+7 903 123-45-67")));
        for foreign in ["+7 701 123-45-67", "+7 601 123-45-67", "+375 29 123-45-67"] {
            assert!(!call_check_supported(&digits(foreign)), "{foreign}");
        }
    }

    /// `DbClientAppCodesTest`: второй код через 20 с — лимит до конца минуты; лимиты по номеру; общий со звонком.
    #[tokio::test]
    async fn rate_limit_is_per_phone_and_shared_with_calls() {
        let db = TestDb::new().await.unwrap();
        let first = issued(&db, "+79031234567", T0).await;
        assert_eq!(first.retry_after(), secs(60));
        let second = issued(&db, "89031234567", T0 + secs(20)).await;
        assert!(
            matches!(second, CodeIssue::RateLimited { retry_after } if retry_after == secs(40))
        );
        assert!(matches!(
            issued(&db, "+79037654321", T0 + secs(20)).await,
            CodeIssue::Issued { .. }
        ));
        let mut tx = db.pool.begin().await.unwrap();
        let call = issue_call(&mut tx, &digits("+79031234567"), T0 + secs(20))
            .await
            .unwrap();
        assert_eq!(
            call,
            CallIssue::RateLimited {
                retry_after: secs(40)
            }
        );
        tx.rollback().await.unwrap();

        // шестой код за час не выпускается
        for i in 1..5 {
            assert!(matches!(
                issued(&db, "+79031234567", T0 + secs(61 * i)).await,
                CodeIssue::Issued { .. }
            ));
        }
        let sixth = issued(&db, "+79031234567", T0 + secs(61 * 5)).await;
        assert!(
            matches!(sixth, CodeIssue::RateLimited { retry_after } if retry_after == HOUR - secs(305))
        );
        let rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM client_app_codes WHERE phone_digits = '79031234567'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(rows, 5);
    }

    /// Одиннадцатый код за сутки не выпускается и сообщает, когда можно.
    #[tokio::test]
    async fn eleventh_code_a_day_is_refused() {
        let db = TestDb::new().await.unwrap();
        for i in 0..10 {
            assert!(matches!(
                issued(&db, "+79031234567", T0 + HOUR * i).await,
                CodeIssue::Issued { .. }
            ));
        }
        let eleventh = issued(&db, "+79031234567", T0 + HOUR * 10).await;
        assert!(
            matches!(eleventh, CodeIssue::RateLimited { retry_after } if retry_after == DAY - HOUR * 10)
        );
    }

    /// Верный код принимается один раз; через 6 минут истёк; после 5 неверных не принимается даже верный;
    /// проверяется только последний код номера; хэш — SHA-256 от id и кода, как в БД.
    #[tokio::test]
    async fn code_is_one_time_expires_and_counts_attempts() {
        let db = TestDb::new().await.unwrap();
        let (id, code) = code_of(issued(&db, "+79031234567", T0).await);
        let stored: String = sqlx::query_scalar(
            "SELECT encode(sha256(convert_to(id::text || $2, 'UTF8')), 'hex') FROM client_app_codes WHERE id = $1",
        )
        .bind(id)
        .bind(code.as_str())
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(stored, code_hash(id, &code));
        assert_eq!(
            checked(&db, "+79031234567", &code, T0 + secs(10)).await,
            CodeCheck::Accepted
        );
        assert_eq!(
            checked(&db, "+79031234567", &code, T0 + secs(11)).await,
            CodeCheck::Expired
        );

        let (_, code) = code_of(issued(&db, "+79031234567", T0 + secs(60)).await);
        assert_eq!(
            checked(&db, "+79031234567", &code, T0 + secs(60) + secs(360)).await,
            CodeCheck::Expired
        );

        let (_, old) = code_of(issued(&db, "+79031234567", T0 + secs(120)).await);
        let (_, code) = code_of(issued(&db, "+79031234567", T0 + secs(180)).await);
        let spent = if old == code {
            0
        } else {
            assert_eq!(
                checked(&db, "+79031234567", &old, T0 + secs(181)).await,
                CodeCheck::Wrong
            );
            1
        };
        for _ in spent..5 {
            assert_eq!(
                checked(&db, "+79031234567", &wrong(&code), T0 + secs(182)).await,
                CodeCheck::Wrong
            );
        }
        assert_eq!(
            checked(&db, "+79031234567", &code, T0 + secs(183)).await,
            CodeCheck::Expired
        );
    }

    /// Двое с одним верным кодом одновременно: блокировка строки даёт вход только одному.
    #[tokio::test]
    async fn concurrent_checks_accept_code_once() {
        let db = TestDb::new().await.unwrap();
        let (_, code) = code_of(issued(&db, "+79031234567", T0).await);
        let attempt = || {
            let pool = db.pool.clone();
            let code = code.clone();
            async move {
                let mut tx = pool.begin().await.unwrap();
                let result = check(&mut tx, &digits("+79031234567"), &code, T0 + secs(1), true)
                    .await
                    .unwrap();
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                tx.commit().await.unwrap();
                result
            }
        };
        let (a, b) = tokio::join!(tokio::spawn(attempt()), tokio::spawn(attempt()));
        let mut results = [a.unwrap(), b.unwrap()];
        results.sort_by_key(|it| *it as u8);
        assert_eq!(results, [CodeCheck::Accepted, CodeCheck::Expired]);
    }

    /// Исходы — способ, исход и причина в строке; код проверяется по последнему коду, а не по звонку.
    #[tokio::test]
    async fn outcomes_and_calls_are_stored() {
        let db = TestDb::new().await.unwrap();
        let (code_id, code) = code_of(issued(&db, "+79031234567", T0).await);
        let mut tx = db.pool.begin().await.unwrap();
        record_outcome(
            &mut tx,
            code_id,
            CodeOutcome::ProviderError,
            Some("TIMEOUT"),
        )
        .await
        .unwrap();
        let CallIssue::Issued { id: call_id, .. } =
            issue_call(&mut tx, &digits("+79031234567"), T0 + secs(61))
                .await
                .unwrap()
        else {
            panic!("лимит");
        };
        call_started(&mut tx, call_id, "check-1", "secret-1")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let rows: Vec<(String, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT channel, outcome, failure_reason, check_id FROM client_app_codes ORDER BY created_at",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            rows,
            [
                (
                    "TELEGRAM".into(),
                    "PROVIDER_ERROR".into(),
                    Some("TIMEOUT".into()),
                    None
                ),
                ("CALL".into(), "SENT".into(), None, Some("check-1".into())),
            ]
        );
        assert_eq!(
            checked(&db, "+79031234567", &code, T0 + secs(62)).await,
            CodeCheck::Accepted
        );
        let mut conn = db.pool.acquire().await.unwrap();
        let call = call_by_secret(&mut conn, &digits("+79031234567"), "secret-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(call.id, call_id);
        assert!(call.active(T0 + secs(62)));
        assert!(!call.active(T0 + secs(61) + CODE_TTL));
        let stored: Option<String> =
            sqlx::query_scalar("SELECT call_secret_hash FROM client_app_codes WHERE id = $1")
                .bind(call_id)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(stored, Some(one_time_token_hash("secret-1")));
        for (phone, secret) in [("+79031234567", "secret-2"), ("+79031234568", "secret-1")] {
            let found = call_by_secret(&mut conn, &digits(phone), secret)
                .await
                .unwrap();
            assert_eq!(found, None, "{phone} {secret}");
        }
    }
}
