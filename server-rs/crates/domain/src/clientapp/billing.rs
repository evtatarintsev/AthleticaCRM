//! Оплата подтверждений входа в кабинет организациями — `VerificationBilling`: выбор плательщика и списание с его
//! баланса. Платит организация с включённым кабинетом и валютой рубль, где у номера доступ «приглашён» или
//! «подключён» (клиент не в архиве, номер в контактах), а баланс выше минус порога долга; из подходящих — с самым
//! свежим приглашением номера. Когда списание доводит долг до порога, владельцам уходит уведомление. Аудита у
//! списаний нет, как в Kotlin: след — строка журнала баланса и `client_app_codes.charged_org_id`.

use athletica_core::auth::Actor;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, OrgId};
use i18n::clientapp::{LOGIN_VERIFICATION_CALL_CHARGE, LOGIN_VERIFICATION_TELEGRAM_CHARGE};
use jiff::Timestamp;
use sqlx::PgConnection;
use uuid::Uuid;

use super::admin::ClientAppConfig;
use super::codes::CodeChannel;
use crate::client_contacts::PhoneDigits;
use crate::notifications::{self, NotificationContent};

/// Доступы номера `$1` в организациях с включённым кабинетом, условие — номер, статус и номер всё ещё в контактах.
const ELIGIBLE_ACCESS: &str = "
    FROM client_app_access a
    JOIN organizations o ON o.id = a.org_id AND o.client_app_enabled
    JOIN clients c ON c.id = a.client_id AND c.org_id = a.org_id AND c.state = 'ACTIVE'
    WHERE a.phone_digits = $1 AND a.status IN ('INVITED', 'CONNECTED')
      AND EXISTS (
          SELECT 1 FROM client_contacts cc
          WHERE cc.org_id = a.org_id AND cc.client_id = a.client_id AND cc.type = 'PHONE'
            AND normalized_phone(cc.value) = a.phone_digits
      )";

/// Организация, которая платит за подтверждение входа номера [phone] при пороге долга из [config]; `None` —
/// платить некому.
pub async fn payer(
    conn: &mut PgConnection,
    phone: &PhoneDigits,
    config: &ClientAppConfig,
) -> Result<Option<OrgId>, AppError> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT a.org_id {ELIGIBLE_ACCESS}
           AND o.currency = 'RUB'
           AND COALESCE((SELECT SUM(j.amount) FROM org_balance_journal j WHERE j.org_id = a.org_id), 0) > -$2
         GROUP BY a.org_id
         ORDER BY max(a.invited_at) DESC, a.org_id
         LIMIT 1"
    ))
    .bind(phone.as_str())
    .bind(config.debt_threshold.to_db())
    .fetch_optional(conn)
    .await?)
}

/// Есть ли у номера [phone] доступ «приглашён» или «подключён» в организации с включённым кабинетом, независимо
/// от баланса.
pub async fn accessible(conn: &mut PgConnection, phone: &PhoneDigits) -> Result<bool, AppError> {
    Ok(
        sqlx::query_scalar(&format!("SELECT EXISTS (SELECT 1 {ELIGIBLE_ACCESS})"))
            .bind(phone.as_str())
            .fetch_one(conn)
            .await?,
    )
}

/// Списывает с организации [org_id] цену подтверждения способом [channel] из [config] за попытку [code_id].
/// Повторный вызов для той же попытки ничего не делает: плательщик записывается в `charged_org_id` один раз. При
/// нулевой цене операции в журнале нет. Если баланс до списания был выше минус порога, а после — нет, владельцам
/// уходит уведомление `ClientAppLoginSuspended` с моментом [now] бизнес-часов.
pub async fn charge(
    tx: &mut PgConnection,
    code_id: Uuid,
    org_id: OrgId,
    channel: CodeChannel,
    config: &ClientAppConfig,
    now: Timestamp,
) -> Result<(), AppError> {
    let claimed = sqlx::query(
        "UPDATE client_app_codes SET charged_org_id = $2 WHERE id = $1 AND charged_org_id IS NULL",
    )
    .bind(code_id)
    .bind(org_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let (price, description) = match channel {
        CodeChannel::Telegram => (config.telegram_price, LOGIN_VERIFICATION_TELEGRAM_CHARGE.ru),
        CodeChannel::Call => (config.call_price, LOGIN_VERIFICATION_CALL_CHARGE.ru),
    };
    if claimed == 0 || price.is_zero() {
        return Ok(());
    }
    let system = crate::org::system_ctx(tx, org_id).await?;
    let after = crate::org_balance::charge(&system, tx, price, description).await?;
    let limit = -config.debt_threshold;
    if after + price > limit && after <= limit {
        let owners: Vec<EmployeeId> =
            sqlx::query_scalar("SELECT id FROM employees WHERE org_id = $1 AND is_owner")
                .bind(org_id)
                .fetch_all(&mut *tx)
                .await?;
        notifications::send(
            Actor::System(&system),
            tx,
            &NotificationContent::ClientAppLoginSuspended,
            &owners,
            now,
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "тесты")]

    use athletica_core::money::{Currency, Money};
    use athletica_core::testing::clientapp::{ClientAppFixture, MOM};

    use super::super::codes::{self, CodeIssue};
    use super::*;

    /// «Сейчас» тестов.
    const NOW: Timestamp = Timestamp::constant(1_900_000_000, 0);

    fn rub(minor: i64) -> Money {
        Money::new(minor, Currency::Rub)
    }

    /// Настройки с ценами [telegram] и [call] копеек и порогом 500 ₽.
    fn config(telegram: i64, call: i64) -> ClientAppConfig {
        ClientAppConfig {
            telegram_price: rub(telegram),
            call_price: rub(call),
            ..crate::clientapp::tests::config()
        }
    }

    fn mom() -> PhoneDigits {
        PhoneDigits::from(MOM).unwrap()
    }

    async fn payer_of(f: &ClientAppFixture) -> Option<OrgId> {
        let mut conn = f.db.pool.acquire().await.unwrap();
        payer(&mut conn, &mom(), &config(0, 0)).await.unwrap()
    }

    async fn accessible_of(f: &ClientAppFixture) -> bool {
        let mut conn = f.db.pool.acquire().await.unwrap();
        accessible(&mut conn, &mom()).await.unwrap()
    }

    /// Строка кода на свой номер — чтобы не упереться в лимит частоты.
    async fn code_id(f: &ClientAppFixture, n: u32) -> Uuid {
        let mut tx = f.db.pool.begin().await.unwrap();
        let phone = PhoneDigits::from(&format!("7900000{n:04}")).unwrap();
        let CodeIssue::Issued { id, .. } = codes::issue(&mut tx, &phone, NOW).await.unwrap() else {
            panic!("лимит");
        };
        tx.commit().await.unwrap();
        id
    }

    async fn charged(
        f: &ClientAppFixture,
        id: Uuid,
        org: OrgId,
        channel: CodeChannel,
        config: &ClientAppConfig,
    ) {
        let mut tx = f.db.pool.begin().await.unwrap();
        charge(&mut tx, id, org, channel, config, NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    /// Описания и остатки списаний за вход организации [org] по возрастанию остатка.
    async fn journal(f: &ClientAppFixture, org: OrgId) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT description, balance_after::text FROM org_balance_journal
             WHERE org_id = $1 AND operation_type = 'login_verification' ORDER BY balance_after",
        )
        .bind(org)
        .fetch_all(&f.db.pool)
        .await
        .unwrap()
    }

    async fn suspended_notices(f: &ClientAppFixture, org: OrgId) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM notifications WHERE org_id = $1 AND content ->> 'kind' = 'client_app_login_suspended'",
        )
        .bind(org)
        .fetch_one(&f.db.pool)
        .await
        .unwrap()
    }

    /// Две организации — платит пригласившая последней; свежая в долгу — платит следующая; единственная в долгу —
    /// плательщика нет, доступ есть.
    #[tokio::test]
    async fn payer_is_latest_solvent_inviter() {
        let f = ClientAppFixture::new().await;
        let dinamo = f.org("Динамо", true).await;
        f.client(dinamo, MOM, Some("INVITED"), "Мама").await;
        let volna = f.org("Волна", true).await;
        f.client(volna, MOM, Some("CONNECTED"), "Мама").await;
        sqlx::query("UPDATE client_app_access SET invited_at = invited_at - interval '1 day' WHERE org_id = $1")
            .bind(dinamo)
            .execute(&f.db.pool)
            .await
            .unwrap();
        assert_eq!(payer_of(&f).await, Some(volna));
        f.balance(volna, "-500.00").await;
        assert_eq!(payer_of(&f).await, Some(dinamo));
        f.balance(dinamo, "-500.01").await;
        assert_eq!(payer_of(&f).await, None);
        assert!(accessible_of(&f).await);
    }

    /// Кабинет выключен, номер без приглашения, «это не я» или организация не в рублях — платить некому.
    #[tokio::test]
    async fn no_payer_without_eligible_access() {
        let f = ClientAppFixture::new().await;
        let off = f.org("Выключен", false).await;
        f.client(off, MOM, Some("INVITED"), "Мама").await;
        let plain = f.org("Без приглашения", true).await;
        f.client(plain, MOM, None, "Мама").await;
        let not_me = f.org("Не я", true).await;
        f.client(not_me, MOM, Some("NOT_ME"), "Мама").await;
        assert_eq!(payer_of(&f).await, None);
        assert!(!accessible_of(&f).await);

        let tenge = f.org("Тенге", true).await;
        sqlx::query("UPDATE organizations SET currency = 'KZT' WHERE id = $1")
            .bind(tenge)
            .execute(&f.db.pool)
            .await
            .unwrap();
        f.client(tenge, MOM, Some("INVITED"), "Мама").await;
        assert_eq!(payer_of(&f).await, None);
        assert!(accessible_of(&f).await);
    }

    /// Цена с наценкой списывается один раз на попытку; бесплатный способ операции не пишет.
    #[tokio::test]
    async fn charge_once_per_attempt_and_skips_free() {
        let f = ClientAppFixture::new().await;
        let volna = f.org("Волна", true).await;
        let id = code_id(&f, 1).await;
        let config = config(150, 0);
        charged(&f, id, volna, CodeChannel::Telegram, &config).await;
        charged(&f, id, volna, CodeChannel::Telegram, &config).await;
        charged(&f, code_id(&f, 2).await, volna, CodeChannel::Call, &config).await;
        assert_eq!(
            journal(&f, volna).await,
            [(
                "Код входа в кабинет, Telegram".to_owned(),
                "-1.50".to_owned()
            )]
        );
    }

    /// Параллельные списания идут по очереди: остатки после каждого — подряд.
    #[tokio::test]
    async fn parallel_charges_are_serialized() {
        let f = ClientAppFixture::new().await;
        let volna = f.org("Волна", true).await;
        f.balance(volna, "10.00").await;
        let config = config(150, 0);
        let ids = [code_id(&f, 1).await, code_id(&f, 2).await];
        let tasks = ids.map(|id| {
            let pool = f.db.pool.clone();
            let config = config.clone();
            tokio::spawn(async move {
                let mut tx = pool.begin().await.unwrap();
                charge(&mut tx, id, volna, CodeChannel::Telegram, &config, NOW)
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
            })
        });
        for task in tasks {
            task.await.unwrap();
        }
        let after: Vec<String> = journal(&f, volna)
            .await
            .into_iter()
            .map(|it| it.1)
            .collect();
        assert_eq!(after, ["7.00", "8.50"]);
    }

    /// Порог пройден списанием за вход — владелец получает одно уведомление; пройден административным списанием —
    /// уведомления нет.
    #[tokio::test]
    async fn crossing_threshold_notifies_owner_once() {
        let f = ClientAppFixture::new().await;
        let volna = f.org("Волна", true).await;
        f.owner(volna).await;
        f.balance(volna, "-499.00").await;
        let config = config(100, 0);
        for n in 0..6 {
            charged(
                &f,
                code_id(&f, n).await,
                volna,
                CodeChannel::Telegram,
                &config,
            )
            .await;
        }
        assert_eq!(suspended_notices(&f, volna).await, 1);

        let dinamo = f.org("Динамо", true).await;
        f.owner(dinamo).await;
        f.balance(dinamo, "-600.00").await;
        charged(
            &f,
            code_id(&f, 10).await,
            dinamo,
            CodeChannel::Telegram,
            &config,
        )
        .await;
        assert_eq!(suspended_notices(&f, dinamo).await, 0);
    }
}
