//! Раздел 6, интеграции каналов связи — реализация `ChannelsApi` (аналог `routes/ChannelsRoutes.kt`,
//! `usecases/channels/UpdateChannel.kt`) и проверка настроек у провайдеров (`ProviderChannelConfigVerifier`).
//!
//! Настройки нового канала и изменённые учётные данные проверяются у провайдера до открытия транзакции: сетевой
//! запрос не держит соединение пула. Включение и выключение канала провайдера не затрагивает. Секреты в ответы не
//! попадают: список отдаёт их маской (`read::channels`).

use std::sync::Arc;

use api::generated::channels::{ChannelsApi, channels_routes};
use api::generated::models::{
    ChannelConfigChange, ChannelListResponse, CreateChannelIntegrationRequest,
    DeleteChannelIntegrationRequest, NewChannelConfig, SetChannelEnabledRequest,
    UpdateChannelIntegrationRequest,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::lang::Lang;
use athletica_core::messaging::ChannelConfig;
use athletica_core::values::kotlin_trim;
use axum::Router;
use domain::channels::{self, ChannelConfigVerifier, VerifierFuture};
use i18n::messaging::{
    CHANNEL_PROVIDER_MISMATCH, SMS_AERO_AUTH_INVALID, SMS_AERO_FIELDS_REQUIRED,
    SMS_AERO_UNAVAILABLE, TELEGRAM_TOKEN_INVALID, TELEGRAM_UNAVAILABLE, sms_aero_sign_not_approved,
    sms_aero_sign_not_found,
};

use crate::smsaero::{SmsAeroApi, SmsAeroCredentials, SmsAeroResult};
use crate::state::AppState;
use crate::telegram::{TelegramBotApi, TelegramResult};

/// Маршруты интеграций каналов над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    channels_routes(state.clone(), state.clone())
}

impl ChannelsApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<ChannelListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::channels::list(&ctx, &mut conn).await
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateChannelIntegrationRequest,
    ) -> Result<(), AppError> {
        let config = self
            .channel_verifier
            .verified(ctx.lang, new_config(body.config))
            .await?;
        let mut tx = self.db.begin().await?;
        channels::add(&ctx, &mut tx, body.id, &body.name, &config).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Меняет имя и настройки по частичному изменению: не переданные секреты берутся из сохранённого конфига; у
    /// провайдера конфиг проверяется, только если учётные данные изменились.
    async fn update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: UpdateChannelIntegrationRequest,
    ) -> Result<(), AppError> {
        let current = {
            let mut tx = self.db.begin().await?;
            let current = channels::config(&ctx, &mut tx, body.id).await?;
            tx.commit().await?;
            current
        };
        let merged = merged_into(body.config, &current, ctx.lang)?;
        let config = if merged == current {
            merged
        } else {
            self.channel_verifier.verified(ctx.lang, merged).await?
        };
        let mut tx = self.db.begin().await?;
        channels::update(&ctx, &mut tx, body.id, &body.name, &config).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn set_enabled(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetChannelEnabledRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        channels::set_enabled(&ctx, &mut tx, body.id, body.enabled).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteChannelIntegrationRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        channels::remove(&ctx, &mut tx, body.id).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Доменный конфиг нового канала; имя Telegram-бота заполнит проверка у провайдера.
fn new_config(config: NewChannelConfig) -> ChannelConfig {
    match config {
        NewChannelConfig::SmscSms(it) => ChannelConfig::SmscSms {
            login: it.login,
            password: it.password,
        },
        NewChannelConfig::SmsAeroSms(it) => ChannelConfig::SmsAeroSms {
            email: it.email,
            api_key: it.api_key,
            sign: it.sign,
        },
        NewChannelConfig::TelegramBot(it) => ChannelConfig::TelegramBot {
            bot_token: it.bot_token,
            bot_username: String::new(),
        },
        NewChannelConfig::TwilioSms(it) => ChannelConfig::TwilioSms {
            account_sid: it.account_sid,
            auth_token: it.auth_token,
            from: it.from,
        },
    }
}

/// Сохранённый конфиг [current] с полями изменения [change]: секрет `None` остаётся сохранённым, имя Telegram-бота
/// — тоже (при новом токене его обновит проверка). Провайдер изменения отличается — `CHANNEL_PROVIDER_MISMATCH`.
fn merged_into(
    change: ChannelConfigChange,
    current: &ChannelConfig,
    lang: Lang,
) -> Result<ChannelConfig, AppError> {
    Ok(match (change, current.clone()) {
        (ChannelConfigChange::SmscSms(it), ChannelConfig::SmscSms { password, .. }) => {
            ChannelConfig::SmscSms {
                login: it.login,
                password: it.password.unwrap_or(password),
            }
        }
        (ChannelConfigChange::SmsAeroSms(it), ChannelConfig::SmsAeroSms { api_key, .. }) => {
            ChannelConfig::SmsAeroSms {
                email: it.email,
                api_key: it.api_key.unwrap_or(api_key),
                sign: it.sign,
            }
        }
        (
            ChannelConfigChange::TelegramBot(it),
            ChannelConfig::TelegramBot {
                bot_token,
                bot_username,
            },
        ) => ChannelConfig::TelegramBot {
            bot_token: it.bot_token.unwrap_or(bot_token),
            bot_username,
        },
        (ChannelConfigChange::TwilioSms(it), ChannelConfig::TwilioSms { auth_token, .. }) => {
            ChannelConfig::TwilioSms {
                account_sid: it.account_sid,
                auth_token: it.auth_token.unwrap_or(auth_token),
                from: it.from,
            }
        }
        _ => {
            return Err(AppError::domain(
                "CHANNEL_PROVIDER_MISMATCH",
                CHANNEL_PROVIDER_MISMATCH.get(lang),
            ));
        }
    })
}

/// Проверка настроек каналов у провайдеров: Telegram-бот — через `getMe` и получает имя бота; SMS Aero — учётные
/// данные и подпись; настройки SMSC и Twilio возвращаются как есть.
pub struct ProviderChannelConfigVerifier {
    /// Клиент Bot API.
    pub telegram: TelegramBotApi,
    /// Клиент SMS Aero.
    pub sms_aero: SmsAeroApi,
}

impl ChannelConfigVerifier for ProviderChannelConfigVerifier {
    fn verified(&self, lang: Lang, config: ChannelConfig) -> VerifierFuture<'_> {
        Box::pin(async move {
            match config {
                ChannelConfig::TelegramBot { bot_token, .. } => {
                    self.verified_telegram(lang, &bot_token).await
                }
                ChannelConfig::SmsAeroSms {
                    email,
                    api_key,
                    sign,
                } => self.verified_sms_aero(lang, &email, &api_key, &sign).await,
                other @ (ChannelConfig::SmscSms { .. } | ChannelConfig::TwilioSms { .. }) => {
                    Ok(other)
                }
            }
        })
    }
}

impl ProviderChannelConfigVerifier {
    /// Токен [token] действителен — конфиг с именем бота из `getMe`. `TELEGRAM_TOKEN_INVALID` — Bot API отклонил
    /// токен; `TELEGRAM_UNAVAILABLE` — Bot API недоступен ни через один прокси или ответил иной ошибкой.
    async fn verified_telegram(&self, lang: Lang, token: &str) -> Result<ChannelConfig, AppError> {
        let token = kotlin_trim(token);
        let invalid =
            || AppError::domain("TELEGRAM_TOKEN_INVALID", TELEGRAM_TOKEN_INVALID.get(lang));
        if token.is_empty() || token.contains('/') {
            return Err(invalid());
        }
        match self.telegram.get_me(token).await? {
            TelegramResult::Ok(me) => Ok(ChannelConfig::TelegramBot {
                bot_token: token.to_owned(),
                bot_username: me.username.unwrap_or_default(),
            }),
            TelegramResult::Error {
                status: 401 | 404, ..
            } => Err(invalid()),
            TelegramResult::Error { .. } | TelegramResult::Unavailable => Err(AppError::domain(
                "TELEGRAM_UNAVAILABLE",
                TELEGRAM_UNAVAILABLE.get(lang),
            )),
        }
    }

    /// Конфиг SMS Aero без пробелов по краям, если SMS Aero принял email и ключ, а подпись есть в аккаунте и
    /// одобрена. `SMS_AERO_FIELDS_REQUIRED` — пустое поле; `SMS_AERO_AUTH_INVALID` — учётные данные отклонены;
    /// `SMS_AERO_SIGN_NOT_FOUND` / `SMS_AERO_SIGN_NOT_APPROVED` — подписи нет или она не одобрена;
    /// `SMS_AERO_UNAVAILABLE` — SMS Aero не ответил или ответил иной ошибкой.
    async fn verified_sms_aero(
        &self,
        lang: Lang,
        email: &str,
        api_key: &str,
        sign: &str,
    ) -> Result<ChannelConfig, AppError> {
        let (email, api_key, sign) = (kotlin_trim(email), kotlin_trim(api_key), kotlin_trim(sign));
        athletica_core::ensure!(
            !email.is_empty() && !api_key.is_empty() && !sign.is_empty(),
            "SMS_AERO_FIELDS_REQUIRED",
            SMS_AERO_FIELDS_REQUIRED.get(lang)
        );
        let unavailable =
            || AppError::domain("SMS_AERO_UNAVAILABLE", SMS_AERO_UNAVAILABLE.get(lang));
        let credentials = SmsAeroCredentials { email, api_key };
        match self.sms_aero.auth(&credentials).await {
            SmsAeroResult::Ok(()) => {}
            SmsAeroResult::Error {
                status: 401 | 403, ..
            } => {
                return Err(AppError::domain(
                    "SMS_AERO_AUTH_INVALID",
                    SMS_AERO_AUTH_INVALID.get(lang),
                ));
            }
            SmsAeroResult::Error { .. }
            | SmsAeroResult::Unavailable
            | SmsAeroResult::NoResponse => return Err(unavailable()),
        }
        let found = match self.sms_aero.sign(&credentials, sign).await {
            SmsAeroResult::Ok(found) => found,
            SmsAeroResult::Error { .. }
            | SmsAeroResult::Unavailable
            | SmsAeroResult::NoResponse => return Err(unavailable()),
        };
        let found = found.ok_or_else(|| {
            AppError::domain(
                "SMS_AERO_SIGN_NOT_FOUND",
                sms_aero_sign_not_found(lang, sign),
            )
        })?;
        athletica_core::ensure!(
            found.approved,
            "SMS_AERO_SIGN_NOT_APPROVED",
            sms_aero_sign_not_approved(lang, sign)
        );
        Ok(ChannelConfig::SmsAeroSms {
            email: email.to_owned(),
            api_key: api_key.to_owned(),
            sign: sign.to_owned(),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use std::sync::Mutex;

    use api::generated::models::{
        ChannelConfigChangeSmsAeroSms, ChannelConfigChangeSmscSms, ChannelConfigChangeTelegramBot,
        ChannelConfigChangeTwilioSms, NewChannelConfigTelegramBot,
    };
    use athletica_core::ids::ChannelIntegrationId;
    use athletica_core::testing::TestDb;
    use athletica_core::values::NonBlankName;
    use axum::body::Body;
    use axum::http::Request;
    use domain::testing::MessagingFixture;

    use super::*;
    use crate::config::Config;
    use crate::telegram::tests::{closed_address, stub};

    /// Проверка-заглушка: Telegram-боту даёт имя `checked_bot`, [reject] — отказ провайдера; конфиги — в [calls].
    #[derive(Default)]
    struct FakeVerifier {
        /// Отвечать отказом провайдера.
        reject: bool,
        /// Проверенные конфиги.
        calls: Mutex<Vec<ChannelConfig>>,
    }

    impl ChannelConfigVerifier for FakeVerifier {
        fn verified(&self, _: Lang, config: ChannelConfig) -> VerifierFuture<'_> {
            self.calls.lock().unwrap().push(config.clone());
            let reject = self.reject;
            Box::pin(async move {
                if reject {
                    return Err(AppError::domain("TELEGRAM_TOKEN_INVALID", "отказ"));
                }
                Ok(match config {
                    ChannelConfig::TelegramBot { bot_token, .. } => ChannelConfig::TelegramBot {
                        bot_token,
                        bot_username: "checked_bot".into(),
                    },
                    other => other,
                })
            })
        }
    }

    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        verifier: Arc<FakeVerifier>,
        state: AppState,
    }

    impl Fixture {
        async fn new(reject: bool) -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            let verifier = Arc::new(FakeVerifier {
                reject,
                ..FakeVerifier::default()
            });
            let state = AppState {
                channel_verifier: verifier.clone(),
                ..AppState::new(&Config::from_lookup(|_| None).unwrap(), db.pool.clone()).unwrap()
            };
            Self {
                db,
                ctx,
                verifier,
                state,
            }
        }

        async fn insert(&self, config: &ChannelConfig) -> ChannelIntegrationId {
            MessagingFixture::new(&self.db.pool)
                .integration(self.ctx.org_id, config, true)
                .await
        }

        async fn update(
            &self,
            id: ChannelIntegrationId,
            change: ChannelConfigChange,
        ) -> Result<(), AppError> {
            self.state
                .update(
                    &mut call(),
                    self.ctx.clone(),
                    UpdateChannelIntegrationRequest {
                        id,
                        name: NonBlankName::try_from("Новое имя".to_owned()).unwrap(),
                        config: change,
                    },
                )
                .await
        }

        async fn stored(&self, id: ChannelIntegrationId) -> (String, ChannelConfig) {
            let (name, config): (String, String) =
                sqlx::query_as("SELECT name, config::text FROM channel_integrations WHERE id = $1")
                    .bind(id)
                    .fetch_one(&self.db.pool)
                    .await
                    .unwrap();
            (name, ChannelConfig::from_json(&config).unwrap())
        }

        fn calls(&self) -> Vec<ChannelConfig> {
            self.verifier.calls.lock().unwrap().clone()
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    fn bot(token: &str, username: &str) -> ChannelConfig {
        ChannelConfig::TelegramBot {
            bot_token: token.into(),
            bot_username: username.into(),
        }
    }

    fn telegram_change(token: Option<&str>) -> ChannelConfigChange {
        ChannelConfigChange::TelegramBot(ChannelConfigChangeTelegramBot {
            bot_token: token.map(str::to_owned),
        })
    }

    #[tokio::test]
    async fn create_verifies_before_saving_and_keeps_secrets_out_of_list() {
        let fx = Fixture::new(false).await;
        let id = ChannelIntegrationId::generate();
        let request = |id| CreateChannelIntegrationRequest {
            id,
            name: NonBlankName::try_from("Бот".to_owned()).unwrap(),
            config: NewChannelConfig::TelegramBot(NewChannelConfigTelegramBot {
                bot_token: "123456789:secret-token".into(),
            }),
        };
        fx.state
            .create(&mut call(), fx.ctx.clone(), request(id))
            .await
            .unwrap();
        assert_eq!(fx.calls(), [bot("123456789:secret-token", "")]);
        assert_eq!(
            fx.stored(id).await.1,
            bot("123456789:secret-token", "checked_bot")
        );
        let list = fx.state.list(&mut call(), fx.ctx.clone()).await.unwrap();
        assert!(
            !serde_json::to_string(&list)
                .unwrap()
                .contains("secret-token")
        );

        let rejected = Fixture::new(true).await;
        let other = ChannelIntegrationId::generate();
        let error = rejected
            .state
            .create(&mut call(), rejected.ctx.clone(), request(other))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TELEGRAM_TOKEN_INVALID");
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM channel_integrations WHERE id = $1")
                .bind(other)
                .fetch_one(&rejected.db.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn rename_or_same_token_does_not_call_provider_and_new_token_does() {
        let fx = Fixture::new(false).await;
        let id = fx.insert(&bot("1:old", "old_bot")).await;
        fx.update(id, telegram_change(None)).await.unwrap();
        fx.update(id, telegram_change(Some("1:old"))).await.unwrap();
        assert!(fx.calls().is_empty());
        assert_eq!(
            fx.stored(id).await,
            ("Новое имя".into(), bot("1:old", "old_bot"))
        );

        fx.update(id, telegram_change(Some("2:new"))).await.unwrap();
        assert_eq!(fx.calls(), [bot("2:new", "old_bot")]);
        assert_eq!(fx.stored(id).await.1, bot("2:new", "checked_bot"));
    }

    #[tokio::test]
    async fn provider_rejection_leaves_channel_unchanged() {
        let fx = Fixture::new(true).await;
        let id = fx.insert(&bot("1:old", "old_bot")).await;
        let error = fx
            .update(id, telegram_change(Some("2:new")))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TELEGRAM_TOKEN_INVALID");
        assert_eq!(fx.stored(id).await.1, bot("1:old", "old_bot"));
    }

    #[tokio::test]
    async fn missing_secrets_are_kept_and_changed_fields_are_verified() {
        let fx = Fixture::new(false).await;
        let twilio = fx.insert(&MessagingFixture::twilio()).await;
        fx.update(
            twilio,
            ChannelConfigChange::TwilioSms(ChannelConfigChangeTwilioSms {
                account_sid: "AC1".into(),
                auth_token: None,
                from: "+15550002".into(),
            }),
        )
        .await
        .unwrap();
        let ChannelConfig::TwilioSms {
            auth_token, from, ..
        } = fx.stored(twilio).await.1
        else {
            panic!("ожидался Twilio");
        };
        assert_eq!((auth_token.as_str(), from.as_str()), ("tok", "+15550002"));
        assert_eq!(fx.calls().len(), 1);

        let smsc = fx
            .insert(&ChannelConfig::SmscSms {
                login: "l".into(),
                password: "old".into(),
            })
            .await;
        let smsc_change = |password: Option<&str>| {
            ChannelConfigChange::SmscSms(ChannelConfigChangeSmscSms {
                login: "l".into(),
                password: password.map(str::to_owned),
            })
        };
        fx.update(smsc, smsc_change(Some("new"))).await.unwrap();
        assert_eq!(
            fx.stored(smsc).await.1,
            ChannelConfig::SmscSms {
                login: "l".into(),
                password: "new".into()
            }
        );

        let aero = ChannelConfig::SmsAeroSms {
            email: "club@example.com".into(),
            api_key: "key".into(),
            sign: "Dinamo".into(),
        };
        let aero_id = fx.insert(&aero).await;
        let calls = fx.calls().len();
        fx.update(
            aero_id,
            ChannelConfigChange::SmsAeroSms(ChannelConfigChangeSmsAeroSms {
                email: "club@example.com".into(),
                api_key: None,
                sign: "Dinamo".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(fx.calls().len(), calls);
        assert_eq!(fx.stored(aero_id).await.1, aero);

        let error = fx.update(aero_id, smsc_change(None)).await.unwrap_err();
        assert_eq!(error.code(), "CHANNEL_PROVIDER_MISMATCH");
        let error = fx.update(twilio, telegram_change(None)).await.unwrap_err();
        assert_eq!(error.code(), "CHANNEL_PROVIDER_MISMATCH");
    }

    #[tokio::test]
    async fn other_org_channel_is_not_found_for_every_command() {
        let fx = Fixture::new(false).await;
        let other = fx.db.ctx().await.unwrap();
        let foreign = MessagingFixture::new(&fx.db.pool)
            .integration(other.org_id, &bot("1:foreign", "foreign_bot"), true)
            .await;
        let error = fx
            .update(foreign, telegram_change(Some("2:new")))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CHANNEL_NOT_FOUND");
        let error = fx
            .state
            .set_enabled(
                &mut call(),
                fx.ctx.clone(),
                SetChannelEnabledRequest {
                    id: foreign,
                    enabled: false,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CHANNEL_NOT_FOUND");
        fx.state
            .delete(
                &mut call(),
                fx.ctx.clone(),
                DeleteChannelIntegrationRequest { id: foreign },
            )
            .await
            .unwrap();
        assert!(fx.calls().is_empty());
        assert_eq!(fx.stored(foreign).await.1, bot("1:foreign", "foreign_bot"));
        assert!(
            fx.state
                .list(&mut call(), fx.ctx.clone())
                .await
                .unwrap()
                .channels
                .is_empty()
        );
    }

    /// Верификатор поверх заглушки провайдера по адресу [url].
    fn provider(url: &str) -> ProviderChannelConfigVerifier {
        ProviderChannelConfigVerifier {
            telegram: TelegramBotApi::new(&[], url).unwrap(),
            sms_aero: SmsAeroApi::new(url).unwrap(),
        }
    }

    async fn code(verifier: &ProviderChannelConfigVerifier, config: ChannelConfig) -> String {
        verifier
            .verified(Lang::Ru, config)
            .await
            .unwrap_err()
            .code()
            .to_owned()
    }

    #[tokio::test]
    async fn telegram_token_is_checked_with_get_me() {
        let (url, seen) = stub(|path: &str| {
            if path.contains("bad") {
                (401, r#"{"ok":false,"error_code":401,"description":"Unauthorized"}"#.into())
            } else if path.contains("busy") {
                (429, r#"{"ok":false,"error_code":429,"description":"Too Many Requests"}"#.into())
            } else {
                (200, r#"{"ok":true,"result":{"id":1,"is_bot":true,"first_name":"Club","username":"club_bot"}}"#.into())
            }
        })
        .await;
        let verifier = provider(&url);
        assert_eq!(
            verifier
                .verified(Lang::Ru, bot(" 1:token ", "spoofed"))
                .await
                .unwrap(),
            bot("1:token", "club_bot")
        );
        assert_eq!(
            code(&verifier, bot("1:bad", "")).await,
            "TELEGRAM_TOKEN_INVALID"
        );
        assert_eq!(
            code(&verifier, bot("1:busy", "")).await,
            "TELEGRAM_UNAVAILABLE"
        );
        for token in ["  ", "1:a/../getMe"] {
            assert_eq!(
                code(&verifier, bot(token, "")).await,
                "TELEGRAM_TOKEN_INVALID"
            );
        }
        assert_eq!(seen.lock().unwrap().len(), 3);
        let down = provider(&closed_address().await);
        assert_eq!(
            code(&down, bot("1:token", "")).await,
            "TELEGRAM_UNAVAILABLE"
        );
        let sms = ChannelConfig::SmscSms {
            login: "l".into(),
            password: "p".into(),
        };
        assert_eq!(down.verified(Lang::Ru, sms.clone()).await.unwrap(), sms);
    }

    #[tokio::test]
    async fn sms_aero_checks_credentials_and_sign() {
        let page = |name: &str, status: u8| {
            format!(
                r#"{{"success":true,"data":[{{"id":1,"name":"{name}","status":{status}}}],"message":null}}"#
            )
        };
        let (url, _) = stub(move |path: &str| {
            let account = path.split('/').nth(1).unwrap_or_default().to_owned();
            if path.ends_with("/auth") {
                return match account.as_str() {
                    "denied" => (401, r#"{"success":false,"message":"Unauthorized"}"#.into()),
                    "broken" => (400, r#"{"success":false,"message":"Bad request"}"#.into()),
                    _ => (200, r#"{"success":true,"data":null}"#.into()),
                };
            }
            match account.as_str() {
                "moderation" => (200, page("Dinamo", 0)),
                "other" => (200, page("dinamo", 1)),
                _ => (200, page("Dinamo", 1)),
            }
        })
        .await;
        let aero = |sign: &str| ChannelConfig::SmsAeroSms {
            email: " club@example.com ".into(),
            api_key: " key ".into(),
            sign: sign.into(),
        };
        let verifier = |account: &str| provider(&format!("{url}/{account}"));
        assert_eq!(
            verifier("ok")
                .verified(Lang::Ru, aero(" Dinamo "))
                .await
                .unwrap(),
            ChannelConfig::SmsAeroSms {
                email: "club@example.com".into(),
                api_key: "key".into(),
                sign: "Dinamo".into(),
            }
        );
        assert_eq!(
            code(&verifier("denied"), aero("Dinamo")).await,
            "SMS_AERO_AUTH_INVALID"
        );
        assert_eq!(
            code(&verifier("broken"), aero("Dinamo")).await,
            "SMS_AERO_UNAVAILABLE"
        );
        assert_eq!(
            code(&verifier("other"), aero("Dinamo")).await,
            "SMS_AERO_SIGN_NOT_FOUND"
        );
        let error = verifier("moderation")
            .verified(Lang::Ru, aero("Dinamo"))
            .await
            .unwrap_err();
        assert_eq!(
            (
                error.code(),
                error
                    .to_string()
                    .contains("Подпись Dinamo ещё не одобрена в SMS Aero")
            ),
            ("SMS_AERO_SIGN_NOT_APPROVED", true)
        );
        let down = provider(&closed_address().await);
        assert_eq!(code(&down, aero("Dinamo")).await, "SMS_AERO_UNAVAILABLE");
        assert_eq!(code(&down, aero("  ")).await, "SMS_AERO_FIELDS_REQUIRED");
    }
}
