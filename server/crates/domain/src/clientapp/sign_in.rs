//! Вход в кабинет клиента кодом в Telegram или звонком — `ClientAppSignIn` с аккаунтами (`ClientAppAccounts`) и
//! фоновая доставка кода (`VerificationCodeDelivery`). Провайдеры вызываются вне транзакций; исходы, потраченные
//! попытки и подтверждение звонка фиксируются до ответа ошибкой. Сроки кодов и сеансов — системное время
//! (аргумент `now`), уведомление о долге — бизнес-часы (аргумент `business_now`), как у Kotlin.

use athletica_core::errors::AppError;
use athletica_core::ids::ClientAppAccountId;
use athletica_core::lang::Lang;
use i18n::clientapp::{
    CLIENT_APP_CALL_PENDING, CLIENT_APP_CALL_UNAVAILABLE, CLIENT_APP_CODE_EXPIRED,
    CLIENT_APP_CODE_WRONG, CLIENT_APP_INVALID_PHONE, CLIENT_APP_LOGIN_SUSPENDED,
    CLIENT_APP_TERMS_REQUIRED,
};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::admin::ClientAppConfig;
use super::billing;
use super::codes::{
    self, CODE_TTL, CallAttempt, CallCheck, CallCheckStart, CallCheckStatus, CallIssue,
    CodeChannel, CodeCheck, CodeDeliveryError, CodeIssue, CodeOutcome, VerificationCode,
    VerificationCodeSender, call_check_supported, phone_tail,
};
use super::sessions::{self, IssuedClientAppSession};
use crate::auth::one_time_token;
use crate::client_contacts::PhoneDigits;

/// Чаще этого статус звонка у провайдера не спрашивается.
const STATUS_INTERVAL: SignedDuration = SignedDuration::from_secs(2);

/// Успешный вход: аккаунт и его новый сеанс.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedIn {
    /// Аккаунт.
    pub account_id: ClientAppAccountId,
    /// Новый сеанс аккаунта.
    pub session: IssuedClientAppSession,
}

/// Исход запроса звонка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallRequest {
    /// Звонок запущен.
    Started {
        /// Через сколько можно запросить следующий код или звонок.
        retry_after: SignedDuration,
        /// Куда звонить.
        call_phone: String,
        /// Тот же номер ссылкой от провайдера.
        call_phone_html: Option<String>,
        /// Сколько действует проверка.
        expires_in: SignedDuration,
        /// Секрет попытки: вход по звонку выполняется только с ним.
        secret: String,
    },
    /// Лимит частоты: звонок не запускался.
    RateLimited {
        /// Через сколько можно запросить следующий код или звонок.
        retry_after: SignedDuration,
    },
}

/// Исход входа, зафиксированный транзакцией: потраченная попытка и подтверждение звонка сохраняются и при ошибке.
enum LoginOutcome {
    /// Нужно принять текущую версию условий.
    TermsRequired,
    /// Код неверный.
    WrongCode,
    /// Код или звонок больше не действует.
    ExpiredCode,
    /// Звонок подтверждён, у номера есть доступы, но все их организации в долгу до порога.
    Suspended,
    /// Вход выполнен.
    Success(SignedIn),
}

impl LoginOutcome {
    /// Вход или ошибка на языке [lang].
    fn signed_in(self, lang: Lang) -> Result<SignedIn, AppError> {
        match self {
            Self::Success(signed_in) => Ok(signed_in),
            Self::TermsRequired => Err(AppError::domain(
                "CLIENT_APP_TERMS_REQUIRED",
                CLIENT_APP_TERMS_REQUIRED.get(lang),
            )),
            Self::WrongCode => Err(AppError::domain(
                "CLIENT_APP_CODE_WRONG",
                CLIENT_APP_CODE_WRONG.get(lang),
            )),
            Self::ExpiredCode => Err(code_expired(lang)),
            Self::Suspended => Err(AppError::domain(
                "CLIENT_APP_LOGIN_SUSPENDED",
                CLIENT_APP_LOGIN_SUSPENDED.get(lang),
            )),
        }
    }
}

/// Действующий аккаунт кабинета: идентификатор и последняя принятая версия условий.
type Account = (ClientAppAccountId, Option<String>);

/// Действующий (не удалённый) аккаунт номера [phone]; `None` — с этим номером ещё не входили.
async fn account_by_phone(
    conn: &mut PgConnection,
    phone: &PhoneDigits,
) -> Result<Option<Account>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, terms_version FROM client_app_accounts WHERE phone_digits = $1 AND deleted_at IS NULL",
    )
    .bind(phone.as_str())
    .fetch_optional(conn)
    .await?)
}

/// Вход в кабинет: пул базы, проверка звонком и настройки кабинета (версия условий, цены, порог долга);
/// [session_ttl] — сколько живёт неактивный сеанс.
pub struct SignIn<'a> {
    /// Пул базы: провайдеры вызываются между транзакциями.
    pub db: &'a PgPool,
    /// Проверка номера звонком.
    pub call_check: &'a dyn CallCheck,
    /// Настройки кабинета.
    pub config: &'a ClientAppConfig,
    /// Сколько живёт неактивный сеанс (срок refresh токена).
    pub session_ttl: SignedDuration,
}

impl SignIn<'_> {
    /// Выпускает код на номер [raw_phone] в момент [now] под лимитами частоты и возвращает номер с исходом. Исход
    /// одинаков для любого номера; доставку кода ([`deliver`]) вызывающий запускает после ответа. [lang] — язык
    /// ошибки разбора номера.
    pub async fn request_code(
        &self,
        raw_phone: &str,
        lang: Lang,
        now: Timestamp,
    ) -> Result<(PhoneDigits, CodeIssue), AppError> {
        let phone = phone(raw_phone, lang)?;
        let mut tx = self.db.begin().await?;
        let issue = codes::issue(&mut tx, &phone, now).await?;
        tx.commit().await?;
        Ok((phone, issue))
    }

    /// Запускает вход звонком на номер [raw_phone] в момент [now]; [ip] — IP человека для провайдера. Попытка
    /// заводится и фиксируется под лимитами частоты до обращения к провайдеру, поэтому неудачный запуск тоже
    /// расходует лимит. Номер не из России и ошибка провайдера — `CLIENT_APP_CALL_UNAVAILABLE`, одинаково для
    /// любого номера. Запущенный звонок выдаётся с секретом попытки; в базе — только его хэш.
    pub async fn request_call(
        &self,
        raw_phone: &str,
        ip: Option<&str>,
        lang: Lang,
        now: Timestamp,
    ) -> Result<CallRequest, AppError> {
        let phone = phone(raw_phone, lang)?;
        athletica_core::ensure!(call_check_supported(&phone), call_unavailable(lang));
        let mut tx = self.db.begin().await?;
        let issue = codes::issue_call(&mut tx, &phone, now).await?;
        tx.commit().await?;
        let (id, retry_after) = match issue {
            CallIssue::Issued { id, retry_after } => (id, retry_after),
            CallIssue::RateLimited { retry_after } => {
                return Ok(CallRequest::RateLimited { retry_after });
            }
        };
        match self.call_check.start(&phone, ip).await {
            CallCheckStart::Started {
                check_id,
                call_phone,
                call_phone_html,
            } => {
                let secret = one_time_token();
                let mut tx = self.db.begin().await?;
                codes::call_started(&mut tx, id, &check_id, &secret).await?;
                tx.commit().await?;
                Ok(CallRequest::Started {
                    retry_after,
                    call_phone,
                    call_phone_html,
                    expires_in: CODE_TTL,
                    secret,
                })
            }
            CallCheckStart::Failed(reason) => {
                let mut tx = self.db.begin().await?;
                codes::record_outcome(&mut tx, id, CodeOutcome::ProviderError, Some(&reason))
                    .await?;
                tx.commit().await?;
                Err(call_unavailable(lang))
            }
        }
    }

    /// Входит по номеру [raw_phone] и коду [raw_code] в момент [now] и открывает сеанс браузера [user_agent] с
    /// адреса [ip]; без кода — по проверке звонком, выданной с секретом [call_secret]. Аккаунт без принятой текущей версии условий входит,
    /// только если [accepted_terms] — текущая версия; иначе верный код или подтверждённый звонок возвращает
    /// `CLIENT_APP_TERMS_REQUIRED` без погашения и траты попытки. [business_now] — момент уведомления о долге.
    #[allow(
        clippy::too_many_arguments,
        reason = "параметры входа, как ClientAppSignIn.login"
    )]
    pub async fn login(
        &self,
        raw_phone: &str,
        raw_code: Option<&str>,
        call_secret: Option<&str>,
        accepted_terms: Option<&str>,
        user_agent: Option<&str>,
        ip: Option<&str>,
        lang: Lang,
        now: Timestamp,
        business_now: Timestamp,
    ) -> Result<SignedIn, AppError> {
        let phone = phone(raw_phone, lang)?;
        let Some(raw_code) = raw_code else {
            let device = Device { user_agent, ip };
            let secret = call_secret.ok_or_else(|| code_expired(lang))?;
            let call = Call {
                phone: &phone,
                secret,
                accepted_terms,
            };
            return self.call_login(call, device, lang, now, business_now).await;
        };
        let code = VerificationCode::parse(raw_code)?;
        let mut tx = self.db.begin().await?;
        let account = account_by_phone(&mut tx, &phone).await?;
        let terms = Some(self.config.terms_version.as_str());
        let can_sign_in =
            account.as_ref().and_then(|it| it.1.as_deref()) == terms || accepted_terms == terms;
        let outcome = match codes::check(&mut tx, &phone, &code, now, can_sign_in).await? {
            CodeCheck::Wrong => LoginOutcome::WrongCode,
            CodeCheck::Expired => LoginOutcome::ExpiredCode,
            CodeCheck::Accepted if can_sign_in => {
                let device = Device { user_agent, ip };
                LoginOutcome::Success(
                    self.signed_in(&mut tx, &phone, account, device, now)
                        .await?,
                )
            }
            CodeCheck::Accepted => LoginOutcome::TermsRequired,
        };
        tx.commit().await?;
        outcome.signed_in(lang)
    }

    /// Вход по проверке звонком [call]: попытка ищется по номеру и секрету, чужой или выдуманный секрет — та же
    /// `CLIENT_APP_CODE_EXPIRED`, что и без звонка, без обращения к провайдеру и без изменения попытки. Статус у
    /// провайдера спрашивается вне транзакции и не чаще раза в [`STATUS_INTERVAL`]; ошибка провайдера — «ждём
    /// звонка». Вход и списание — в короткой транзакции
    /// под блокировкой строки проверки с её перепроверкой, поэтому параллельные опросы не дадут двух входов. Если у
    /// номера есть доступы, но платить некому, вход отклоняется `CLIENT_APP_LOGIN_SUSPENDED`; если доступов нет,
    /// человек входит в пустой аккаунт за счёт платформы.
    async fn call_login(
        &self,
        Call {
            phone,
            secret,
            accepted_terms,
        }: Call<'_>,
        device: Device<'_>,
        lang: Lang,
        now: Timestamp,
        business_now: Timestamp,
    ) -> Result<SignedIn, AppError> {
        let call = {
            let mut conn = self.db.acquire().await?;
            codes::call_by_secret(&mut conn, phone, secret).await?
        };
        let call = call
            .filter(|it| it.active(now))
            .ok_or_else(|| code_expired(lang))?;
        if call.confirmed_at.is_none() {
            self.confirmed(phone, &call, lang, now).await?;
        }
        let mut tx = self.db.begin().await?;
        let outcome = async {
            let locked = codes::locked_call(&mut tx, call.id).await?;
            let Some(locked) = locked.filter(|it| it.active(now)) else {
                return Ok::<_, AppError>(LoginOutcome::ExpiredCode);
            };
            if locked.confirmed_at.is_none() {
                codes::call_confirmed(&mut tx, locked.id, now).await?;
            }
            let account = account_by_phone(&mut tx, phone).await?;
            let terms = Some(self.config.terms_version.as_str());
            if account.as_ref().and_then(|it| it.1.as_deref()) != terms && accepted_terms != terms {
                return Ok(LoginOutcome::TermsRequired);
            }
            let payer = billing::payer(&mut tx, phone, self.config).await?;
            if payer.is_none() && billing::accessible(&mut tx, phone).await? {
                return Ok(LoginOutcome::Suspended);
            }
            codes::call_used(&mut tx, locked.id, now).await?;
            if let Some(payer) = payer {
                billing::charge(
                    &mut tx,
                    locked.id,
                    payer,
                    CodeChannel::Call,
                    self.config,
                    business_now,
                )
                .await?;
            }
            Ok(LoginOutcome::Success(
                self.signed_in(&mut tx, phone, account, device, now).await?,
            ))
        }
        .await?;
        tx.commit().await?;
        outcome.signed_in(lang)
    }

    /// Спрашивает у провайдера, подтверждён ли звонок [call] номера [phone], не чаще раза в [`STATUS_INTERVAL`].
    /// Возвращается, только если подтверждён; иначе записывает момент запроса и отвечает `CLIENT_APP_CALL_PENDING`
    /// или, если проверка истекла, `CLIENT_APP_CODE_EXPIRED`.
    async fn confirmed(
        &self,
        phone: &PhoneDigits,
        call: &CallAttempt,
        lang: Lang,
        now: Timestamp,
    ) -> Result<(), AppError> {
        if call
            .status_checked_at
            .is_some_and(|checked| now.duration_since(checked) < STATUS_INTERVAL)
        {
            return Err(call_pending(lang));
        }
        let check_id = call.check_id.as_deref().unwrap_or_default();
        let status = self.call_check.status(check_id).await;
        if status == CallCheckStatus::Confirmed {
            return Ok(());
        }
        if let CallCheckStatus::Failed(reason) = &status {
            tracing::warn!(
                "Статус звонка входа в кабинет на *{} не получен: {reason}",
                phone_tail(phone)
            );
        }
        let mut tx = self.db.begin().await?;
        codes::call_status_checked(&mut tx, call.id, now).await?;
        tx.commit().await?;
        Err(if status == CallCheckStatus::Expired {
            code_expired(lang)
        } else {
            call_pending(lang)
        })
    }

    /// Открывает сеанс номера [phone] с аккаунтом [account] (`None` — новый аккаунт) с устройства [device],
    /// принимая текущую версию условий.
    async fn signed_in(
        &self,
        tx: &mut PgConnection,
        phone: &PhoneDigits,
        account: Option<Account>,
        device: Device<'_>,
        now: Timestamp,
    ) -> Result<SignedIn, AppError> {
        let terms = self.config.terms_version.as_str();
        let account_id = match account {
            Some((id, accepted)) => {
                if accepted.as_deref() != Some(terms) {
                    sqlx::query(
                        "UPDATE client_app_accounts SET terms_accepted_at = $2, terms_version = $3 WHERE id = $1",
                    )
                    .bind(id)
                    .bind(now.to_sqlx())
                    .bind(terms)
                    .execute(&mut *tx)
                    .await?;
                }
                id
            }
            None => {
                let id = ClientAppAccountId::generate();
                sqlx::query(
                    "INSERT INTO client_app_accounts (id, phone_digits, created_at, terms_accepted_at, terms_version)
                     VALUES ($1, $2, $3, $3, $4)",
                )
                .bind(id)
                .bind(phone.as_str())
                .bind(now.to_sqlx())
                .bind(terms)
                .execute(&mut *tx)
                .await?;
                id
            }
        };
        let session = sessions::open(
            tx,
            account_id,
            device.user_agent,
            device.ip,
            now,
            now - self.session_ttl,
        )
        .await?;
        Ok(SignedIn {
            account_id,
            session,
        })
    }
}

/// Вход звонком: номер, секрет попытки из ответа на запрос звонка и принятая версия условий.
#[derive(Clone, Copy)]
struct Call<'a> {
    /// Номер, которым входят.
    phone: &'a PhoneDigits,
    /// Секрет попытки.
    secret: &'a str,
    /// Версия условий, которую человек принял сейчас.
    accepted_terms: Option<&'a str>,
}

/// Браузер или приложение, с которого входят.
#[derive(Clone, Copy)]
struct Device<'a> {
    /// Заголовок `User-Agent`.
    user_agent: Option<&'a str>,
    /// IP клиента.
    ip: Option<&'a str>,
}

/// Доставляет код [code] строки [code_id] на [phone] отправителем [sender] — `VerificationCodeDelivery`: запускается
/// в фоне после ответа на запрос кода, поэтому время ответа не зависит от номера и провайдера. Нет плательщика —
/// код не отправляется; исход записывается в строку кода, отправленный код оплачивает плательщик с уведомлением о
/// долге в момент [business_now]. Ошибки пишутся в журнал (последние 4 цифры номера, без кода).
pub async fn deliver(
    db: &PgPool,
    sender: &dyn VerificationCodeSender,
    config: &ClientAppConfig,
    phone: &PhoneDigits,
    code_id: Uuid,
    code: &VerificationCode,
    business_now: Timestamp,
) {
    let delivered = async {
        let payer = {
            let mut conn = db.acquire().await?;
            billing::payer(&mut conn, phone, config).await?
        };
        let Some(payer) = payer else {
            let mut tx = db.begin().await?;
            codes::record_outcome(&mut tx, code_id, CodeOutcome::NoPayer, None).await?;
            tx.commit().await?;
            tracing::info!(
                "Код входа в кабинет на *{} не отправлен: нет организации-плательщика",
                phone_tail(phone)
            );
            return Ok(());
        };
        let sent = sender.send(phone, code).await;
        let mut tx = db.begin().await?;
        match sent {
            Ok(()) => {
                codes::record_outcome(&mut tx, code_id, CodeOutcome::Sent, None).await?;
                billing::charge(
                    &mut tx,
                    code_id,
                    payer,
                    CodeChannel::Telegram,
                    config,
                    business_now,
                )
                .await?;
            }
            Err(CodeDeliveryError::Undeliverable) => {
                codes::record_outcome(&mut tx, code_id, CodeOutcome::Undeliverable, None).await?;
            }
            Err(CodeDeliveryError::Failed(reason)) => {
                codes::record_outcome(&mut tx, code_id, CodeOutcome::ProviderError, Some(&reason))
                    .await?;
            }
        }
        tx.commit().await?;
        Ok::<_, AppError>(())
    }
    .await;
    if let Err(err) = delivered {
        tracing::error!(
            "Доставка кода входа в кабинет на *{}: {err}",
            phone_tail(phone)
        );
    }
}

/// Номер из [raw]: только цифры и символы оформления, после нормализации 10–15 цифр (E.164); иначе `INVALID_PHONE`
/// на языке [lang].
fn phone(raw: &str, lang: Lang) -> Result<PhoneDigits, AppError> {
    let formatted = !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '(' | ')' | '-' | ' '));
    PhoneDigits::from(raw)
        .filter(|it| formatted && (10..=15).contains(&it.as_str().len()))
        .ok_or_else(|| AppError::domain("INVALID_PHONE", CLIENT_APP_INVALID_PHONE.get(lang)))
}

/// Код или звонок больше не действует.
fn code_expired(lang: Lang) -> AppError {
    AppError::domain("CLIENT_APP_CODE_EXPIRED", CLIENT_APP_CODE_EXPIRED.get(lang))
}

/// Звонка ещё не было.
fn call_pending(lang: Lang) -> AppError {
    AppError::domain("CLIENT_APP_CALL_PENDING", CLIENT_APP_CALL_PENDING.get(lang))
}

/// Вход звонком недоступен.
fn call_unavailable(lang: Lang) -> AppError {
    AppError::domain(
        "CLIENT_APP_CALL_UNAVAILABLE",
        CLIENT_APP_CALL_UNAVAILABLE.get(lang),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "тесты")]

    use std::sync::Mutex;

    use athletica_core::money::{Currency, Money};
    use athletica_core::testing::clientapp::{ClientAppFixture, MOM};

    use super::super::codes::ProviderFuture;
    use super::*;

    /// «Сейчас» тестов.
    const T0: Timestamp = Timestamp::constant(1_900_000_000, 0);

    fn secs(n: i64) -> SignedDuration {
        SignedDuration::from_secs(n)
    }

    /// Заглушка проверки звонком — `StubCallCheck`.
    struct StubCallCheck {
        /// Исход запуска.
        start: Mutex<CallCheckStart>,
        /// Статус проверки.
        status: Mutex<CallCheckStatus>,
        /// Номера и IP запусков.
        started: Mutex<Vec<(String, Option<String>)>>,
        /// Число запросов статуса.
        status_requests: Mutex<u32>,
    }

    impl StubCallCheck {
        fn new() -> Self {
            Self {
                start: Mutex::new(CallCheckStart::Started {
                    check_id: "check-1".into(),
                    call_phone: "78005008275".into(),
                    call_phone_html: None,
                }),
                status: Mutex::new(CallCheckStatus::Pending),
                started: Mutex::default(),
                status_requests: Mutex::new(0),
            }
        }

        fn set_status(&self, status: CallCheckStatus) {
            *self.status.lock().unwrap() = status;
        }
    }

    impl CallCheck for StubCallCheck {
        fn start<'a>(
            &'a self,
            phone: &'a PhoneDigits,
            ip: Option<&'a str>,
        ) -> ProviderFuture<'a, CallCheckStart> {
            self.started
                .lock()
                .unwrap()
                .push((phone.as_str().to_owned(), ip.map(str::to_owned)));
            let start = self.start.lock().unwrap().clone();
            Box::pin(async move { start })
        }

        fn status<'a>(&'a self, _: &'a str) -> ProviderFuture<'a, CallCheckStatus> {
            *self.status_requests.lock().unwrap() += 1;
            let status = self.status.lock().unwrap().clone();
            Box::pin(async move { status })
        }
    }

    /// Отправитель, который запоминает номера и отвечает [answer] — `RecordingSender`.
    struct RecordingSender {
        /// Ответ отправки.
        answer: Result<(), CodeDeliveryError>,
        /// Номера отправленных кодов.
        sent: Mutex<Vec<String>>,
    }

    impl VerificationCodeSender for RecordingSender {
        fn send<'a>(
            &'a self,
            phone: &'a PhoneDigits,
            _: &'a VerificationCode,
        ) -> ProviderFuture<'a, Result<(), CodeDeliveryError>> {
            self.sent.lock().unwrap().push(phone.as_str().to_owned());
            let answer = self.answer.clone();
            Box::pin(async move { answer })
        }
    }

    fn config(terms: &str) -> ClientAppConfig {
        ClientAppConfig {
            terms_version: terms.into(),
            telegram_price: Money::new(150, Currency::Rub),
            call_price: Money::new(100, Currency::Rub),
            ..crate::clientapp::tests::config()
        }
    }

    fn sign_in<'a>(
        f: &'a ClientAppFixture,
        calls: &'a StubCallCheck,
        config: &'a ClientAppConfig,
    ) -> SignIn<'a> {
        SignIn {
            db: &f.db.pool,
            call_check: calls,
            config,
            session_ttl: SignedDuration::from_hours(60 * 24),
        }
    }

    fn code_of(issue: CodeIssue) -> VerificationCode {
        match issue {
            CodeIssue::Issued { code, .. } => code,
            CodeIssue::RateLimited { .. } => panic!("лимит частоты"),
        }
    }

    fn error_code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    /// Текст бизнес-ошибки [err].
    fn message(err: AppError) -> String {
        match err {
            AppError::Domain { message, .. } => message,
            other => other.to_string(),
        }
    }

    /// Вход с кодом [code] и принятой версией [accepted] в момент [at].
    async fn login(
        s: &SignIn<'_>,
        code: Option<&str>,
        accepted: Option<&str>,
        at: Timestamp,
    ) -> Result<SignedIn, AppError> {
        s.login(
            MOM,
            code,
            None,
            accepted,
            Some("Safari"),
            None,
            Lang::Ru,
            at,
            T0,
        )
        .await
    }

    /// Вход звонком с секретом [secret] и принятой версией [accepted] в момент [at].
    async fn by_call(
        s: &SignIn<'_>,
        secret: &str,
        accepted: Option<&str>,
        at: Timestamp,
    ) -> Result<SignedIn, AppError> {
        s.login(
            MOM,
            None,
            Some(secret),
            accepted,
            Some("Safari"),
            None,
            Lang::Ru,
            at,
            T0,
        )
        .await
    }

    /// Запускает звонок на номер мамы в момент [at] и возвращает секрет попытки.
    async fn call_secret(s: &SignIn<'_>, at: Timestamp) -> String {
        match s.request_call(MOM, None, Lang::Ru, at).await.unwrap() {
            CallRequest::Started { secret, .. } => secret,
            CallRequest::RateLimited { .. } => panic!("лимит"),
        }
    }

    async fn count(f: &ClientAppFixture, sql: &str) -> i64 {
        sqlx::query_scalar(sql).fetch_one(&f.db.pool).await.unwrap()
    }

    /// Ответ для постороннего и приглашённого номера одинаков.
    #[tokio::test]
    async fn stranger_and_invited_get_same_answer() {
        let f = ClientAppFixture::new().await;
        let org = f.org("Динамо", true).await;
        f.client(org, MOM, Some("INVITED"), "Мама").await;
        let (calls, config) = (StubCallCheck::new(), config("v2"));
        let s = sign_in(&f, &calls, &config);
        let (_, invited) = s.request_code(MOM, Lang::Ru, T0).await.unwrap();
        let (_, stranger) = s
            .request_code("+7 999 000-00-00", Lang::Ru, T0)
            .await
            .unwrap();
        assert_eq!(invited.retry_after(), secs(60));
        assert_eq!(stranger.retry_after(), secs(60));
    }

    /// Без верного кода наличие аккаунта и версия условий не раскрываются; пять неверных попыток гасят код.
    #[tokio::test]
    async fn wrong_code_reveals_nothing_and_attempts_are_limited() {
        for version in [None, Some("v1"), Some("v2")] {
            let f = ClientAppFixture::new().await;
            if let Some(version) = version {
                sqlx::query(
                    "INSERT INTO client_app_accounts (id, phone_digits, created_at, terms_accepted_at, terms_version)
                     VALUES (gen_random_uuid(), '79031234567', $2, $2, $1)",
                )
                .bind(version)
                .bind(T0.to_sqlx())
                .execute(&f.db.pool)
                .await
                .unwrap();
            }
            let (calls, config) = (StubCallCheck::new(), config("v2"));
            let s = sign_in(&f, &calls, &config);
            assert_eq!(
                error_code(login(&s, Some("000000"), None, T0).await),
                "CLIENT_APP_CODE_EXPIRED"
            );
            let code = code_of(s.request_code(MOM, Lang::Ru, T0).await.unwrap().1);
            let wrong = if code.as_str() == "000000" {
                "111111"
            } else {
                "000000"
            };
            for _ in 0..5 {
                assert_eq!(
                    error_code(login(&s, Some(wrong), None, T0).await),
                    "CLIENT_APP_CODE_WRONG"
                );
            }
            assert_eq!(
                count(&f, "SELECT max(attempts)::bigint FROM client_app_codes").await,
                5
            );
            assert_eq!(
                error_code(login(&s, Some(code.as_str()), None, T0).await),
                "CLIENT_APP_CODE_EXPIRED"
            );
        }
    }

    /// Первый вход требует условий и не тратит попытку; новая версия условий требует принятия заново; тот же
    /// номер в другом формате — тот же аккаунт.
    #[tokio::test]
    async fn terms_are_required_until_accepted() {
        let f = ClientAppFixture::new().await;
        let calls = StubCallCheck::new();
        let (v1, v2) = (config("v1"), config("v2"));
        let s = sign_in(&f, &calls, &v1);
        let code = code_of(s.request_code(MOM, Lang::Ru, T0).await.unwrap().1);
        for _ in 0..2 {
            let refused = login(&s, Some(code.as_str()), None, T0).await.unwrap_err();
            assert_eq!(refused.code(), "CLIENT_APP_TERMS_REQUIRED");
            assert_eq!(
                message(refused),
                "Примите условия использования, чтобы войти"
            );
        }
        assert_eq!(
            count(&f, "SELECT max(attempts)::bigint FROM client_app_codes").await,
            0
        );
        let first = login(&s, Some(code.as_str()), Some("v1"), T0)
            .await
            .unwrap();

        let s = sign_in(&f, &calls, &v2);
        let issue = s.request_code("89031234567", Lang::Ru, T0 + secs(61));
        let code = code_of(issue.await.unwrap().1);
        assert_eq!(
            error_code(login(&s, Some(code.as_str()), Some("v1"), T0 + secs(62)).await),
            "CLIENT_APP_TERMS_REQUIRED"
        );
        let second = login(&s, Some(code.as_str()), Some("v2"), T0 + secs(62))
            .await
            .unwrap();
        assert_eq!(first.account_id, second.account_id);
        assert_ne!(first.session.id, second.session.id);
        let version: String = sqlx::query_scalar("SELECT terms_version FROM client_app_accounts")
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
        assert_eq!(version, "v2");
        let agent: String =
            sqlx::query_scalar("SELECT user_agent FROM client_app_sessions LIMIT 1")
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(agent, "Safari");
    }

    /// Кривой номер — `INVALID_PHONE` на код, звонок и вход без траты лимита; номер с оформлением принимается.
    #[tokio::test]
    async fn malformed_phone_is_refused_without_spending_limit() {
        let f = ClientAppFixture::new().await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        for raw in ["+796343s14676", "+796343146", "1234567890123456", "abc"] {
            let requested = s.request_code(raw, Lang::Ru, T0).await.unwrap_err();
            assert_eq!(requested.code(), "INVALID_PHONE");
            assert_eq!(message(requested), "Проверьте номер телефона");
            let logged = s
                .login(
                    raw,
                    Some("000000"),
                    None,
                    None,
                    None,
                    None,
                    Lang::Ru,
                    T0,
                    T0,
                )
                .await;
            assert_eq!(error_code(logged), "INVALID_PHONE");
            assert_eq!(
                error_code(s.request_call(raw, None, Lang::Ru, T0).await),
                "INVALID_PHONE"
            );
        }
        assert_eq!(count(&f, "SELECT count(*) FROM client_app_codes").await, 0);
        assert!(calls.started.lock().unwrap().is_empty());
        code_of(
            s.request_code("8 (963) 431-46-76", Lang::Ru, T0)
                .await
                .unwrap()
                .1,
        );
    }

    /// Звонок для постороннего номера — номер для звонка, затем вход в пустой аккаунт без списаний; номер не из
    /// России — недоступно без обращения к провайдеру и без траты лимита.
    #[tokio::test]
    async fn call_for_stranger_signs_in_without_charge() {
        let f = ClientAppFixture::new().await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        assert_eq!(
            error_code(s.request_call("+7 701 123-45-67", None, Lang::Ru, T0).await),
            "CLIENT_APP_CALL_UNAVAILABLE"
        );
        assert!(calls.started.lock().unwrap().is_empty());
        let started = s
            .request_call(MOM, Some("203.0.113.7"), Lang::Ru, T0)
            .await
            .unwrap();
        let CallRequest::Started { secret, .. } = &started else {
            panic!("лимит");
        };
        assert_eq!(
            started,
            CallRequest::Started {
                retry_after: secs(60),
                call_phone: "78005008275".into(),
                call_phone_html: None,
                expires_in: CODE_TTL,
                secret: secret.clone(),
            }
        );
        assert_eq!(
            calls.started.lock().unwrap().as_slice(),
            [("79031234567".to_owned(), Some("203.0.113.7".to_owned()))]
        );
        calls.set_status(CallCheckStatus::Confirmed);
        by_call(&s, secret, Some("v1"), T0 + secs(10))
            .await
            .unwrap();
        assert_eq!(
            count(&f, "SELECT count(*) FROM org_balance_journal").await,
            0
        );
        let row: (String, String, bool) =
            sqlx::query_as("SELECT channel, outcome, used_at IS NOT NULL FROM client_app_codes")
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(row, ("CALL".into(), "SENT".into(), true));
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(11)).await),
            "CLIENT_APP_CODE_EXPIRED"
        );
    }

    /// Звонок не запустился — ошибка провайдера сохранена и учтена в лимите.
    #[tokio::test]
    async fn failed_call_start_is_stored_and_spends_limit() {
        let f = ClientAppFixture::new().await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        *calls.start.lock().unwrap() = CallCheckStart::Failed("TIMEOUT".into());
        let s = sign_in(&f, &calls, &config);
        assert_eq!(
            error_code(s.request_call(MOM, None, Lang::Ru, T0).await),
            "CLIENT_APP_CALL_UNAVAILABLE"
        );
        let row: (String, String) =
            sqlx::query_as("SELECT outcome, failure_reason FROM client_app_codes")
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(row, ("PROVIDER_ERROR".into(), "TIMEOUT".into()));
        assert!(matches!(
            s.request_call(MOM, None, Lang::Ru, T0 + secs(20))
                .await
                .unwrap(),
            CallRequest::RateLimited { .. }
        ));
    }

    /// Ждём звонка — провайдер не чаще раза в 2 с, ошибка статуса — тоже ожидание; затем вход и списание с
    /// пригласившей организации.
    #[tokio::test]
    async fn call_login_polls_provider_and_charges_payer() {
        let f = ClientAppFixture::new().await;
        let org = f.org("Волна", true).await;
        f.client(org, MOM, Some("INVITED"), "Мама").await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        let secret = &call_secret(&s, T0).await;
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(3)).await),
            "CLIENT_APP_CALL_PENDING"
        );
        calls.set_status(CallCheckStatus::Failed("TIMEOUT".into()));
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(4)).await),
            "CLIENT_APP_CALL_PENDING"
        );
        assert_eq!(*calls.status_requests.lock().unwrap(), 1);
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(6)).await),
            "CLIENT_APP_CALL_PENDING"
        );
        calls.set_status(CallCheckStatus::Confirmed);
        by_call(&s, secret, Some("v1"), T0 + secs(9)).await.unwrap();
        assert_eq!(*calls.status_requests.lock().unwrap(), 3);
        let charged: Vec<(String, String)> = sqlx::query_as(
            "SELECT description, amount::text FROM org_balance_journal WHERE org_id = $1",
        )
        .bind(org)
        .fetch_all(&f.db.pool)
        .await
        .unwrap();
        assert_eq!(charged, [("Вход в кабинет, звонок".into(), "-1.00".into())]);
    }

    /// Время вышло или проверка истекла у провайдера — `CLIENT_APP_CODE_EXPIRED`; без согласия с условиями —
    /// `TERMS_REQUIRED`, а после согласия вход без нового обращения к провайдеру.
    #[tokio::test]
    async fn call_expiry_and_terms() {
        let f = ClientAppFixture::new().await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        let secret = &call_secret(&s, T0).await;
        calls.set_status(CallCheckStatus::Confirmed);
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(360)).await),
            "CLIENT_APP_CODE_EXPIRED"
        );
        calls.set_status(CallCheckStatus::Expired);
        let secret = &call_secret(&s, T0 + secs(420)).await;
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(423)).await),
            "CLIENT_APP_CODE_EXPIRED"
        );

        calls.set_status(CallCheckStatus::Confirmed);
        let secret = &call_secret(&s, T0 + secs(490)).await;
        let requests = *calls.status_requests.lock().unwrap();
        assert_eq!(
            error_code(by_call(&s, secret, None, T0 + secs(493)).await),
            "CLIENT_APP_TERMS_REQUIRED"
        );
        calls.set_status(CallCheckStatus::Pending);
        by_call(&s, secret, Some("v1"), T0 + secs(494))
            .await
            .unwrap();
        assert_eq!(*calls.status_requests.lock().unwrap(), requests + 1);
    }

    /// Все организации номера в долгу — вход звонком временно недоступен, списаний нет.
    #[tokio::test]
    async fn call_login_is_suspended_when_all_orgs_are_in_debt() {
        let f = ClientAppFixture::new().await;
        let org = f.org("Волна", true).await;
        f.client(org, MOM, Some("CONNECTED"), "Мама").await;
        f.balance(org, "-500.00").await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        let secret = &call_secret(&s, T0).await;
        calls.set_status(CallCheckStatus::Confirmed);
        assert_eq!(
            error_code(by_call(&s, secret, Some("v1"), T0 + secs(3)).await),
            "CLIENT_APP_LOGIN_SUSPENDED"
        );
        let charges =
            "SELECT count(*) FROM org_balance_journal WHERE operation_type = 'login_verification'";
        assert_eq!(count(&f, charges).await, 0);
    }

    /// Подтверждённый звонок без секрета или с чужим секретом не даёт входа, не трогает попытку и провайдера;
    /// звонок, запрошенный посторонним на тот же номер позже, не отменяет попытку мамы — она входит по своему
    /// секрету (issue #420).
    #[tokio::test]
    async fn call_login_requires_secret_of_attempt() {
        let f = ClientAppFixture::new().await;
        let (calls, config) = (StubCallCheck::new(), config("v1"));
        let s = sign_in(&f, &calls, &config);
        let mom = call_secret(&s, T0).await;
        let stranger = call_secret(&s, T0 + secs(61)).await;
        calls.set_status(CallCheckStatus::Confirmed);
        let row = "SELECT count(*) FROM client_app_codes
                   WHERE confirmed_at IS NOT NULL OR status_checked_at IS NOT NULL OR used_at IS NOT NULL";
        for at in [T0 + secs(62), T0 + secs(63)] {
            for secret in [None, Some("выдуманный")] {
                let refused = s
                    .login(MOM, None, secret, Some("v1"), None, None, Lang::Ru, at, T0)
                    .await;
                assert_eq!(error_code(refused), "CLIENT_APP_CODE_EXPIRED");
            }
        }
        assert_eq!(*calls.status_requests.lock().unwrap(), 0);
        assert_eq!(count(&f, row).await, 0);
        by_call(&s, &mom, Some("v1"), T0 + secs(64)).await.unwrap();
        assert_eq!(
            error_code(by_call(&s, &mom, Some("v1"), T0 + secs(65)).await),
            "CLIENT_APP_CODE_EXPIRED"
        );
        assert_eq!(*calls.status_requests.lock().unwrap(), 1);
        assert_ne!(mom, stranger);
    }

    /// Доставка: нет плательщика — код не отправляется; нельзя доставить или ошибка провайдера — исход записан,
    /// списания нет; отправлено — списание с плательщика.
    #[tokio::test]
    async fn delivery_records_outcome_and_charges_only_sent_codes() {
        let f = ClientAppFixture::new().await;
        let config = config("v1");
        let phone = PhoneDigits::from(MOM).unwrap();
        let delivered = |answer: Result<(), CodeDeliveryError>, at: Timestamp| {
            let (f, config, phone) = (&f, &config, &phone);
            async move {
                let mut tx = f.db.pool.begin().await.unwrap();
                let CodeIssue::Issued { id, code, .. } =
                    codes::issue(&mut tx, phone, at).await.unwrap()
                else {
                    panic!("лимит");
                };
                tx.commit().await.unwrap();
                let sender = RecordingSender {
                    answer,
                    sent: Mutex::default(),
                };
                deliver(&f.db.pool, &sender, config, phone, id, &code, T0).await;
                let row: (String, String, Option<String>, Option<Uuid>) = sqlx::query_as(
                    "SELECT channel, outcome, failure_reason, charged_org_id FROM client_app_codes WHERE id = $1",
                )
                .bind(id)
                .fetch_one(&f.db.pool)
                .await
                .unwrap();
                (row, sender.sent.into_inner().unwrap())
            }
        };
        let (row, sent) = delivered(Ok(()), T0).await;
        assert_eq!(row, ("TELEGRAM".into(), "NO_PAYER".into(), None, None));
        assert!(sent.is_empty());

        let org = f.org("Волна", true).await;
        f.client(org, MOM, Some("INVITED"), "Мама").await;
        let (row, _) = delivered(Err(CodeDeliveryError::Undeliverable), T0 + secs(61)).await;
        assert_eq!(row, ("TELEGRAM".into(), "UNDELIVERABLE".into(), None, None));
        let failed = Err(CodeDeliveryError::Failed("BALANCE_NOT_ENOUGH".into()));
        let (row, _) = delivered(failed, T0 + secs(122)).await;
        let reason = Some("BALANCE_NOT_ENOUGH".to_owned());
        assert_eq!(
            row,
            ("TELEGRAM".into(), "PROVIDER_ERROR".into(), reason, None)
        );
        assert_eq!(
            count(&f, "SELECT count(*) FROM org_balance_journal").await,
            0
        );

        let (row, sent) = delivered(Ok(()), T0 + secs(183)).await;
        assert_eq!(row, ("TELEGRAM".into(), "SENT".into(), None, Some(org.0)));
        assert_eq!(sent, ["79031234567"]);
        let charges: Vec<String> =
            sqlx::query_scalar("SELECT description FROM org_balance_journal")
                .fetch_all(&f.db.pool)
                .await
                .unwrap();
        assert_eq!(charges, ["Код входа в кабинет, Telegram"]);
    }
}
