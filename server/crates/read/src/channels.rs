//! Список каналов связи организации — аналог `read/channels/DbChannelListView`.

use api::generated::models::{
    ChannelIntegrationSchema, ChannelListResponse, ChannelSettingsSchema,
    ChannelSettingsSchemaSmsAeroSms, ChannelSettingsSchemaSmscSms,
    ChannelSettingsSchemaTelegramBot, ChannelSettingsSchemaTwilioSms, ChannelShareSchema,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ChannelIntegrationId;
use athletica_core::messaging::{ChannelConfig, secret_mask};
use sqlx::PgConnection;

/// Каналы организации [ctx] в порядке создания: настройки без секретов (токены — маской, пароль SMSC не
/// передаётся) и ссылка на бота, если его имя известно.
pub async fn list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<ChannelListResponse, AppError> {
    let rows: Vec<(ChannelIntegrationId, String, String, bool)> = sqlx::query_as(
        "SELECT id, name, config::text AS config, enabled
         FROM channel_integrations
         WHERE org_id = $1
         ORDER BY created_at",
    )
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    let channels = rows
        .into_iter()
        .map(|(id, name, config, enabled)| {
            let config = ChannelConfig::from_json(&config)?;
            Ok(ChannelIntegrationSchema {
                id,
                name,
                share: share(&config),
                settings: settings(config),
                enabled,
            })
        })
        .collect::<Result<_, AppError>>()?;
    Ok(ChannelListResponse { channels })
}

/// Настройки провайдера для показа: секреты — маской, пароль SMSC не передаётся.
fn settings(config: ChannelConfig) -> ChannelSettingsSchema {
    match config {
        ChannelConfig::SmscSms { login, .. } => {
            ChannelSettingsSchema::SmscSms(ChannelSettingsSchemaSmscSms { login })
        }
        ChannelConfig::SmsAeroSms {
            email,
            api_key,
            sign,
        } => ChannelSettingsSchema::SmsAeroSms(ChannelSettingsSchemaSmsAeroSms {
            email,
            sign,
            api_key_mask: secret_mask(&api_key),
        }),
        ChannelConfig::TelegramBot {
            bot_token,
            bot_username,
        } => ChannelSettingsSchema::TelegramBot(ChannelSettingsSchemaTelegramBot {
            token_mask: secret_mask(&bot_token),
            bot_username,
        }),
        ChannelConfig::TwilioSms {
            account_sid,
            auth_token,
            from,
        } => ChannelSettingsSchema::TwilioSms(ChannelSettingsSchemaTwilioSms {
            account_sid,
            auth_token_mask: secret_mask(&auth_token),
            from,
        }),
    }
}

/// Ссылка на бота для каналов-ботов с известным именем; `None` для остальных.
fn share(config: &ChannelConfig) -> Option<ChannelShareSchema> {
    match config {
        ChannelConfig::TelegramBot { bot_username, .. } if !bot_username.trim().is_empty() => {
            Some(ChannelShareSchema {
                url: format!("https://t.me/{bot_username}"),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тестовая фикстура")]
mod tests {
    use athletica_core::testing::TestDb;

    use super::*;

    async fn insert(db: &TestDb, ctx: &EmployeeCtx, name: &str, config: &str, enabled: bool) {
        sqlx::query(
            "INSERT INTO channel_integrations (id, org_id, name, config, enabled)
             VALUES ($1, $2, $3, $4::jsonb, $5)",
        )
        .bind(ChannelIntegrationId::generate())
        .bind(ctx.org_id)
        .bind(name)
        .bind(config)
        .bind(enabled)
        .execute(&db.pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn secrets_are_masked_and_bot_gets_share_link() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let token = "123456789:AAH-abcdefghijklmnopqrstuvwxyz0a1B9";
        insert(
            &db,
            &ctx,
            "Бот",
            &format!(r#"{{"type":"telegram_bot","botToken":"{token}","botUsername":"club_bot"}}"#),
            false,
        )
        .await;
        insert(
            &db,
            &ctx,
            "SMSC",
            r#"{"type":"smsc_sms","login":"club","password":"p4ssw0rd-secret"}"#,
            true,
        )
        .await;
        insert(
            &db,
            &ctx,
            "Twilio",
            r#"{"type":"twilio_sms","accountSid":"AC123","authToken":"twilio-auth-token-f3c2","from":"+15550001"}"#,
            true,
        )
        .await;
        insert(
            &db,
            &ctx,
            "SMS Aero",
            r#"{"type":"sms_aero_sms","email":"club@example.com","apiKey":"aero-api-key-Xy7Q","sign":"Dinamo"}"#,
            true,
        )
        .await;
        insert(
            &db,
            &ctx,
            "Старый бот",
            r#"{"type":"telegram_bot","botToken":"1:old"}"#,
            true,
        )
        .await;
        let other = db.ctx().await.unwrap();
        insert(
            &db,
            &other,
            "Чужой",
            r#"{"type":"smsc_sms","login":"x","password":"y"}"#,
            true,
        )
        .await;

        let mut conn = db.pool.acquire().await.unwrap();
        let response = list(&ctx, &mut conn).await.unwrap();
        assert_eq!(
            response
                .channels
                .iter()
                .map(|it| it.settings.clone())
                .collect::<Vec<_>>(),
            [
                ChannelSettingsSchema::TelegramBot(ChannelSettingsSchemaTelegramBot {
                    token_mask: "••••a1B9".into(),
                    bot_username: "club_bot".into(),
                }),
                ChannelSettingsSchema::SmscSms(ChannelSettingsSchemaSmscSms {
                    login: "club".into()
                }),
                ChannelSettingsSchema::TwilioSms(ChannelSettingsSchemaTwilioSms {
                    account_sid: "AC123".into(),
                    auth_token_mask: "••••f3c2".into(),
                    from: "+15550001".into(),
                }),
                ChannelSettingsSchema::SmsAeroSms(ChannelSettingsSchemaSmsAeroSms {
                    email: "club@example.com".into(),
                    sign: "Dinamo".into(),
                    api_key_mask: "••••Xy7Q".into(),
                }),
                ChannelSettingsSchema::TelegramBot(ChannelSettingsSchemaTelegramBot {
                    token_mask: "••••".into(),
                    bot_username: String::new(),
                }),
            ]
        );
        assert_eq!(
            response
                .channels
                .iter()
                .map(|it| it.share.as_ref().map(|share| share.url.as_str()))
                .collect::<Vec<_>>(),
            [Some("https://t.me/club_bot"), None, None, None, None]
        );
        let json = serde_json::to_string(&response).unwrap();
        [
            token,
            "p4ssw0rd-secret",
            "twilio-auth-token-f3c2",
            "aero-api-key-Xy7Q",
        ]
        .iter()
        .for_each(|secret| assert!(!json.contains(secret), "секрет {secret} попал в ответ"));
    }
}
