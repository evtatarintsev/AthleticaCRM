//! DB-тесты кабинета клиента — аналог Kotlin `DbClientAppAccessesTest`, `ClientAppAdminTest`,
//! `ClientAppConnectionsTest`, `DbClientAppAbsenceNoticesTest`, загрузок справки из `MedicalCertificateActionsTest`
//! и активности из `ClientAppViewsTest`. Доменных событий кабинет не пишет: изменения — аудит, задачи и outbox
//! сообщений, это проверяется в каждом сценарии с записью.
#![allow(clippy::unwrap_used, reason = "тесты")]

use athletica_core::auth::{ClientAccountCtx, EmployeeCtx};
use athletica_core::enums::ClientAppAccessStatus;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, OrgId, SessionId, UploadId};
use athletica_core::money::{Currency, Money};
use athletica_core::testing::clientapp::{ClientAppFixture, MOM};
use athletica_core::testing::employee_ctx;
use jiff::civil::{date, time};
use jiff::{SignedDuration, Timestamp};

use super::admin::{self, BulkInvite, ClientAppConfig};
use super::{ClientAppAccess, by_client, by_phone, connections, notices, touch};
use crate::client_contacts::PhoneDigits;
use crate::medical_certificates;
use crate::uploads::StoredUpload;

/// Номер папы.
const DAD: &str = "+7 903 765-43-21";

/// «Сейчас» тестов: 07.01.2030, 09:00 UTC — через шесть дней после приглашений фикстуры.
const NOW: Timestamp = Timestamp::constant(1_894_006_800, 0);

/// Настройки кабинета тестов: порог долга 500 ₽, условия `v1`, вход бесплатный.
pub(super) fn config() -> ClientAppConfig {
    ClientAppConfig {
        public_url: "https://clients.example.com".into(),
        debt_threshold: Money::new(50_000, Currency::Rub),
        terms_version: "v1".into(),
        telegram_price: Money::zero(Currency::Rub),
        call_price: Money::zero(Currency::Rub),
    }
}

/// Цифры номера [phone].
fn digits(phone: &str) -> PhoneDigits {
    PhoneDigits::from(phone).unwrap()
}

/// Код ошибки результата [result].
fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
    result.unwrap_err().code().to_owned()
}

/// Число строк запроса [sql] с параметром [id].
async fn count(fixture: &ClientAppFixture, sql: &str, id: uuid::Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap()
}

/// Доменных событий в базе нет.
async fn assert_no_events(fixture: &ClientAppFixture) {
    let events: i64 = sqlx::query_scalar("SELECT count(*) FROM domain_events")
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap();
    assert_eq!(events, 0);
}

/// Статусы доступов клиента [client_id] по номерам глазами сотрудника [ctx].
async fn statuses(
    fixture: &ClientAppFixture,
    ctx: &EmployeeCtx,
    client_id: ClientId,
) -> Vec<(String, ClientAppAccessStatus)> {
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    by_client(ctx, &mut conn, client_id)
        .await
        .unwrap()
        .iter()
        .map(|it| (it.phone().as_str().to_owned(), it.status()))
        .collect()
}

/// Единственный доступ клиента [client_id] глазами сотрудника [ctx].
async fn single(
    fixture: &ClientAppFixture,
    ctx: &EmployeeCtx,
    client_id: ClientId,
) -> ClientAppAccess {
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let mut all = by_client(ctx, &mut conn, client_id).await.unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

#[tokio::test]
async fn by_client_has_access_per_phone_ignoring_format_not_invited_by_default() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, "8 (903) 123-45-67", None, "Иван").await;
    fixture.phone(org, ivan, "+79031234567").await;
    fixture.phone(org, ivan, DAD).await;

    assert_eq!(
        statuses(&fixture, &ctx, ivan).await,
        vec![
            ("79031234567".into(), ClientAppAccessStatus::NotInvited),
            ("79037654321".into(), ClientAppAccessStatus::NotInvited),
        ]
    );
}

#[tokio::test]
async fn invite_connect_disable_and_invite_again_after_not_me_and_disable() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, None, "Иван").await;
    let mut tx = fixture.db.pool.begin().await.unwrap();
    let ClientAppAccess::NotInvited(fresh) =
        by_client(&ctx, &mut tx, ivan).await.unwrap().remove(0)
    else {
        panic!("номер не приглашён")
    };

    let invited = fresh.invite(&mut tx, Some("SMS"), NOW).await.unwrap();
    let connected = invited.connect(&mut tx, NOW).await.unwrap();
    let disabled = connected.disable(&mut tx, NOW).await.unwrap();
    let later = NOW + SignedDuration::from_hours(1);
    let again = disabled.invite(&mut tx, None, later).await.unwrap();
    let not_me = again.reject_as_not_me(&mut tx, later).await.unwrap();
    let last = not_me.invite(&mut tx, Some("SMS"), later).await.unwrap();
    tx.commit().await.unwrap();

    let ClientAppAccess::Invited(stored) = single(&fixture, &ctx, ivan).await else {
        panic!("номер приглашён")
    };
    assert_eq!(stored.record(), last.record());
    assert_eq!(stored.record().invited_at, later);
    assert_eq!(stored.record().status_changed_at, later);
    assert_eq!(stored.record().invite_channel.as_deref(), Some("SMS"));
    assert_eq!(
        stored.remind_available_at(),
        later + SignedDuration::from_hours(24)
    );
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn transition_from_stale_status_is_rejected() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, Some("INVITED"), "Иван").await;
    let ClientAppAccess::Invited(stale) = single(&fixture, &ctx, ivan).await else {
        panic!("номер приглашён")
    };
    let mut tx = fixture.db.pool.begin().await.unwrap();
    let ClientAppAccess::Invited(current) = by_client(&ctx, &mut tx, ivan).await.unwrap().remove(0)
    else {
        panic!("номер приглашён")
    };
    current.connect(&mut tx, NOW).await.unwrap();

    assert_eq!(
        code(stale.reject_as_not_me(&mut tx, NOW).await),
        "CLIENT_APP_ACCESS_CHANGED"
    );
}

#[tokio::test]
async fn phone_removed_after_card_was_loaded_cannot_be_invited() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, None, "Иван").await;
    let maria = fixture.client(org, DAD, Some("DISABLED"), "Мария").await;
    let ClientAppAccess::NotInvited(fresh) = single(&fixture, &ctx, ivan).await else {
        panic!("номер не приглашён")
    };
    let ClientAppAccess::Disabled(disabled) = single(&fixture, &ctx, maria).await else {
        panic!("номер отключён")
    };
    sqlx::query("DELETE FROM client_contacts")
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    let mut tx = fixture.db.pool.begin().await.unwrap();

    assert_eq!(
        code(fresh.invite(&mut tx, None, NOW).await),
        "CLIENT_APP_ACCESS_CHANGED"
    );
    assert_eq!(
        code(disabled.invite(&mut tx, None, NOW).await),
        "CLIENT_APP_ACCESS_CHANGED"
    );
}

#[tokio::test]
async fn by_phone_isolates_orgs_and_hides_archived_disabled_cabinet_and_removed_phone() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let volna = fixture.org("Волна", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    fixture.client(volna, MOM, Some("INVITED"), "Пётр").await;
    fixture.client(volna, DAD, Some("INVITED"), "Чужой").await;
    let removed = fixture.client(volna, MOM, Some("CONNECTED"), "Олег").await;
    sqlx::query("DELETE FROM client_contacts WHERE client_id = $1")
        .bind(removed)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    let ctx = fixture.owner(dynamo).await;
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let phone_view = async |conn: &mut sqlx::PgConnection| {
        let mut view: Vec<(OrgId, ClientAppAccessStatus)> = by_phone(conn, &digits(MOM))
            .await
            .unwrap()
            .iter()
            .map(|it| (it.record().unwrap().org_id, it.status()))
            .collect();
        view.sort_by_key(|it| it.0 != dynamo);
        view
    };

    let all = phone_view(&mut conn).await;
    sqlx::query("UPDATE clients SET state = 'ARCHIVED' WHERE id = $1")
        .bind(ivan)
        .execute(&mut *conn)
        .await
        .unwrap();
    let archived = phone_view(&mut conn).await;
    sqlx::query("UPDATE clients SET state = 'ACTIVE' WHERE id = $1")
        .bind(ivan)
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query("UPDATE organizations SET client_app_enabled = false WHERE id = $1")
        .bind(dynamo)
        .execute(&mut *conn)
        .await
        .unwrap();
    let cabinet_off = phone_view(&mut conn).await;

    assert_eq!(
        all,
        vec![
            (dynamo, ClientAppAccessStatus::Connected),
            (volna, ClientAppAccessStatus::Invited)
        ]
    );
    assert_eq!(archived, vec![(volna, ClientAppAccessStatus::Invited)]);
    assert_eq!(cabinet_off, archived);
    assert_eq!(
        statuses(&fixture, &ctx, ivan).await,
        vec![("79031234567".into(), ClientAppAccessStatus::Connected)]
    );
}

#[tokio::test]
async fn enabling_requires_permission_rubles_and_balance_and_is_audited() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", false).await;
    let owner = fixture.owner(org).await;
    let clerk = employee_ctx(org);
    let tenge = EmployeeCtx {
        currency: Currency::Kzt,
        ..owner.clone()
    };
    let mut tx = fixture.db.pool.begin().await.unwrap();

    assert_eq!(
        code(admin::set_enabled(&clerk, &mut tx, &config(), true).await),
        "PERMISSION_DENIED"
    );
    assert_eq!(
        code(admin::set_enabled(&tenge, &mut tx, &config(), true).await),
        "CLIENT_APP_CURRENCY_UNSUPPORTED"
    );
    fixture.balance(org, "-500.00").await;
    assert_eq!(
        code(admin::set_enabled(&owner, &mut tx, &config(), true).await),
        "CLIENT_APP_BALANCE_BELOW_THRESHOLD"
    );
    assert!(
        admin::login_suspended(&owner, &mut tx, &config())
            .await
            .unwrap()
    );
    fixture.balance(org, "0.01").await;
    admin::set_enabled(&owner, &mut tx, &config(), true)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    assert!(super::settings::enabled(&mut conn, org).await.unwrap());
    let audit: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT data FROM audit_logs WHERE org_id = $1 AND entity_type = 'client_app_settings'",
    )
    .bind(org)
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    assert_eq!(audit, vec![serde_json::json!({"enabled": true})]);
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn debt_accumulated_while_enabled_keeps_cabinet_and_suspends_login() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let owner = fixture.owner(org).await;
    fixture.balance(org, "-700.00").await;
    let mut conn = fixture.db.pool.acquire().await.unwrap();

    assert!(super::settings::enabled(&mut conn, org).await.unwrap());
    assert!(
        admin::login_suspended(&owner, &mut conn, &config())
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn invite_client_with_two_phones_notifies_both_without_client_data() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    fixture.sms(org).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, None, "Иван Петров").await;
    fixture.phone(org, ivan, DAD).await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    let notified = admin::invite(&ctx, &mut tx, &config(), ivan, NOW)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert!(notified);
    assert_eq!(
        statuses(&fixture, &ctx, ivan).await,
        vec![
            ("79031234567".into(), ClientAppAccessStatus::Invited),
            ("79037654321".into(), ClientAppAccessStatus::Invited),
        ]
    );
    let addresses: Vec<String> = sqlx::query_scalar(
        "SELECT recipient_address FROM message_deliveries WHERE org_id = $1 ORDER BY recipient_address",
    )
    .bind(org)
    .fetch_all(&fixture.db.pool)
    .await
    .unwrap();
    assert_eq!(addresses, vec!["+79031234567", "+79037654321"]);
    let bodies: Vec<String> = sqlx::query_scalar("SELECT body FROM messages WHERE org_id = $1")
        .bind(org)
        .fetch_all(&fixture.db.pool)
        .await
        .unwrap();
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].contains("Динамо") && bodies[0].contains("https://clients.example.com"));
    assert!(!bodies[0].contains("Иван"));
    let audit: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT data FROM audit_logs WHERE org_id = $1 AND entity_type = 'client_app_access' ORDER BY data->>'phone'",
    )
    .bind(org)
    .fetch_all(&fixture.db.pool)
    .await
    .unwrap();
    let channel: uuid::Uuid =
        sqlx::query_scalar("SELECT id FROM channel_integrations WHERE org_id = $1")
            .bind(org)
            .fetch_one(&fixture.db.pool)
            .await
            .unwrap();
    assert_eq!(
        audit,
        vec![
            serde_json::json!({"status": "INVITED", "phone": "79031234567", "notifiedVia": channel}),
            serde_json::json!({"status": "INVITED", "phone": "79037654321", "notifiedVia": channel}),
        ]
    );
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn invite_without_channel_works_silently_and_disabled_cabinet_rejects() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, Some("NOT_ME"), "Иван").await;
    let maria = fixture.client(org, DAD, Some("DISABLED"), "Мария").await;
    let off = fixture.org("Волна", false).await;
    let off_ctx = fixture.owner(off).await;
    let petr = fixture.client(off, MOM, None, "Пётр").await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    let ivan_notified = admin::invite(&ctx, &mut tx, &config(), ivan, NOW)
        .await
        .unwrap();
    admin::invite(&ctx, &mut tx, &config(), maria, NOW)
        .await
        .unwrap();
    let disabled = admin::invite(&off_ctx, &mut tx, &config(), petr, NOW).await;
    tx.commit().await.unwrap();

    assert!(!ivan_notified);
    assert_eq!(code(disabled), "CLIENT_APP_DISABLED");
    assert_eq!(
        single(&fixture, &ctx, ivan).await.status(),
        ClientAppAccessStatus::Invited
    );
    assert_eq!(
        single(&fixture, &ctx, maria).await.status(),
        ClientAppAccessStatus::Invited
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM message_deliveries WHERE org_id = $1",
            org.0
        )
        .await,
        0
    );
}

#[tokio::test]
async fn bulk_invite_counts_reruns_and_skips_not_me_disabled_and_foreign_org() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    fixture.sms(org).await;
    let ctx = fixture.owner(org).await;
    let ready = [
        fixture.client(org, MOM, None, "Иван").await,
        fixture.client(org, DAD, None, "Мария").await,
    ];
    let not_me = fixture
        .client(org, "+7 900 000-00-01", Some("NOT_ME"), "Олег")
        .await;
    let disabled = fixture
        .client(org, "+7 900 000-00-02", Some("DISABLED"), "Павел")
        .await;
    let volna = fixture.org("Волна", true).await;
    let foreign = fixture.client(volna, MOM, None, "Чужой").await;
    let clerk = employee_ctx(org);

    let mut tx = fixture.db.pool.begin().await.unwrap();
    let denied = admin::bulk_invite(&clerk, &mut tx, &config(), None, NOW).await;
    let first = admin::bulk_invite(&ctx, &mut tx, &config(), None, NOW)
        .await
        .unwrap();
    let second = admin::bulk_invite(&ctx, &mut tx, &config(), None, NOW)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(code(denied), "PERMISSION_DENIED");
    assert_eq!(
        first,
        BulkInvite {
            invited: 2,
            notified: true
        }
    );
    assert_eq!(
        second,
        BulkInvite {
            invited: 0,
            notified: true
        }
    );
    for client in ready {
        assert_eq!(
            single(&fixture, &ctx, client).await.status(),
            ClientAppAccessStatus::Invited
        );
    }
    assert_eq!(
        fixture.status(not_me, "+7 900 000-00-01").await.as_deref(),
        Some("NOT_ME")
    );
    assert_eq!(
        fixture
            .status(disabled, "+7 900 000-00-02")
            .await
            .as_deref(),
        Some("DISABLED")
    );
    assert_eq!(fixture.status(foreign, MOM).await, None);
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM message_deliveries WHERE org_id = $1",
            org.0
        )
        .await,
        2
    );
}

#[tokio::test]
async fn remind_once_a_day_and_disable_only_invited_or_connected() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    fixture.sms(org).await;
    let ctx = fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, Some("INVITED"), "Иван").await;
    let oleg = fixture.client(org, DAD, Some("NOT_ME"), "Олег").await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    let first = admin::remind(&ctx, &mut tx, &config(), ivan, &digits(MOM), NOW)
        .await
        .unwrap();
    let soon = admin::remind(
        &ctx,
        &mut tx,
        &config(),
        ivan,
        &digits(MOM),
        NOW + SignedDuration::from_hours(23),
    )
    .await;
    let not_me = admin::disable(&ctx, &mut tx, oleg, &digits(DAD), NOW).await;
    tx.commit().await.unwrap();

    assert!(first);
    assert_eq!(code(soon), "CLIENT_APP_REMIND_TOO_SOON");
    assert_eq!(code(not_me), "CLIENT_APP_ACCESS_CHANGED");
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM message_deliveries WHERE org_id = $1",
            org.0
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM audit_logs WHERE org_id = $1 AND entity_type = 'client_app_access'",
            org.0
        )
        .await,
        1
    );

    let mut tx = fixture.db.pool.begin().await.unwrap();
    admin::remind(
        &ctx,
        &mut tx,
        &config(),
        ivan,
        &digits(MOM),
        NOW + SignedDuration::from_hours(24),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn disable_in_one_org_keeps_other_org_profiles_and_sessions() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let volna = fixture.org("Волна", true).await;
    let ctx = fixture.owner(dynamo).await;
    let dynamo_ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let volna_ivan = fixture.client(volna, MOM, Some("CONNECTED"), "Иван").await;
    let account = fixture.account(MOM).await;
    session(&fixture, &account).await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    admin::disable(&ctx, &mut tx, dynamo_ivan, &digits(MOM), NOW)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(
        fixture.status(dynamo_ivan, MOM).await.as_deref(),
        Some("DISABLED")
    );
    assert_eq!(
        fixture.status(volna_ivan, MOM).await.as_deref(),
        Some("CONNECTED")
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM client_app_sessions WHERE account_id = $1",
            account.account_id.0
        )
        .await,
        1
    );
}

/// Сеанс аккаунта [account] в базе.
async fn session(fixture: &ClientAppFixture, account: &ClientAccountCtx) {
    sqlx::query(
        "INSERT INTO client_app_sessions (id, account_id, platform, created_at, last_seen_at, refresh_jti, rotated_at)
         VALUES ($1, $2, 'WEB', $3, $3, gen_random_uuid(), $3)",
    )
    .bind(account.session_id)
    .bind(account.account_id)
    .bind(jiff_sqlx::ToSqlx::to_sqlx(NOW))
    .execute(&fixture.db.pool)
    .await
    .unwrap();
}

/// Число задач по клиенту [client_id].
async fn tasks(fixture: &ClientAppFixture, client_id: ClientId) -> i64 {
    count(
        fixture,
        "SELECT count(*) FROM tasks WHERE client_id = $1",
        client_id.0,
    )
    .await
}

#[tokio::test]
async fn connect_all_invited_children_of_org_only_and_not_without_invitation() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let children = [
        fixture.client(dynamo, MOM, Some("INVITED"), "Иван").await,
        fixture.client(dynamo, MOM, Some("INVITED"), "Мария").await,
    ];
    let volna = fixture.org("Волна", true).await;
    let volna_ivan = fixture.client(volna, MOM, Some("INVITED"), "Иван").await;
    let spartak = fixture.org("Спартак", true).await;
    fixture.client(spartak, MOM, None, "Пётр").await;
    let account = fixture.account(MOM).await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    connections::connect(&account, &mut tx, dynamo, NOW)
        .await
        .unwrap();
    let uninvited = connections::connect(&account, &mut tx, spartak, NOW).await;
    tx.commit().await.unwrap();

    for child in children {
        assert_eq!(
            fixture.status(child, MOM).await.as_deref(),
            Some("CONNECTED")
        );
    }
    assert_eq!(
        fixture.status(volna_ivan, MOM).await.as_deref(),
        Some("INVITED")
    );
    assert_eq!(code(uninvited), "CLIENT_APP_INVITATION_NOT_FOUND");
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn not_me_marks_each_invited_client_with_one_open_task() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let invited = [
        fixture.client(dynamo, MOM, Some("INVITED"), "Иван").await,
        fixture.client(dynamo, MOM, Some("INVITED"), "Мария").await,
    ];
    let connected = fixture.client(dynamo, MOM, Some("CONNECTED"), "Олег").await;
    let account = fixture.account(MOM).await;
    let not_me = async || {
        let mut tx = fixture.db.pool.begin().await.unwrap();
        connections::not_me(&account, &mut tx, dynamo, NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    };
    let reinvite = async || {
        sqlx::query("UPDATE client_app_access SET status = 'INVITED' WHERE status = 'NOT_ME'")
            .execute(&fixture.db.pool)
            .await
            .unwrap();
    };

    not_me().await;
    for client in invited {
        assert_eq!(fixture.status(client, MOM).await.as_deref(), Some("NOT_ME"));
        assert_eq!(tasks(&fixture, client).await, 1);
    }
    assert_eq!(
        fixture.status(connected, MOM).await.as_deref(),
        Some("CONNECTED")
    );
    assert_eq!(tasks(&fixture, connected).await, 0);
    let (title, description): (String, String) =
        sqlx::query_as("SELECT title, description FROM tasks WHERE client_id = $1")
            .bind(invited[0])
            .fetch_one(&fixture.db.pool)
            .await
            .unwrap();
    assert_eq!(title, "Проверьте номер телефона");
    assert!(description.contains("79031234567"), "{description}");

    reinvite().await;
    not_me().await;
    assert_eq!(tasks(&fixture, invited[0]).await, 1);

    sqlx::query(
        "UPDATE tasks SET status = 'COMPLETED', completed_at = TIMESTAMPTZ '2030-01-07 09:00:00Z'",
    )
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    reinvite().await;
    not_me().await;
    assert_eq!(tasks(&fixture, invited[0]).await, 2);
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn account_deletion_disables_accesses_ends_sessions_and_depersonalizes() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let volna = fixture.org("Волна", false).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let maria = fixture.client(dynamo, MOM, Some("NOT_ME"), "Мария").await;
    let petr = fixture.client(volna, MOM, Some("INVITED"), "Пётр").await;
    let stranger = fixture
        .client(dynamo, DAD, Some("CONNECTED"), "Чужой")
        .await;
    let account = fixture.account(MOM).await;
    session(&fixture, &account).await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    connections::delete_account(&account, &mut tx, NOW)
        .await
        .unwrap();
    let again = connections::delete_account(&account, &mut tx, NOW).await;
    tx.commit().await.unwrap();

    assert!(matches!(again, Err(AppError::SessionRevoked)));
    assert_eq!(fixture.status(ivan, MOM).await.as_deref(), Some("DISABLED"));
    assert_eq!(fixture.status(maria, MOM).await.as_deref(), Some("NOT_ME"));
    assert_eq!(fixture.status(petr, MOM).await.as_deref(), Some("DISABLED"));
    assert_eq!(
        fixture.status(stranger, DAD).await.as_deref(),
        Some("CONNECTED")
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM client_app_sessions WHERE account_id = $1",
            account.account_id.0
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM client_app_accounts WHERE id = $1 AND phone_digits IS NULL AND deleted_at IS NOT NULL",
            account.account_id.0
        )
        .await,
        1
    );
}

#[tokio::test]
async fn touch_marks_own_org_access_at_most_every_five_minutes() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let volna = fixture.org("Волна", true).await;
    let dynamo_ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let volna_ivan = fixture.client(volna, MOM, Some("CONNECTED"), "Иван").await;
    let account = fixture.account(MOM).await;
    let profile = ClientAppFixture::profile(&account, volna, volna_ivan);
    let last_seen = async |client: ClientId| -> Option<Timestamp> {
        let seen: Option<jiff_sqlx::Timestamp> =
            sqlx::query_scalar("SELECT last_seen_at FROM client_app_access WHERE client_id = $1")
                .bind(client)
                .fetch_one(&fixture.db.pool)
                .await
                .unwrap();
        seen.map(|it| it.to_jiff())
    };
    let mut conn = fixture.db.pool.acquire().await.unwrap();

    touch(&profile, &mut conn, NOW).await.unwrap();
    touch(&profile, &mut conn, NOW + SignedDuration::from_mins(4))
        .await
        .unwrap();
    assert_eq!(last_seen(volna_ivan).await, Some(NOW));
    touch(&profile, &mut conn, NOW + SignedDuration::from_mins(6))
        .await
        .unwrap();
    assert_eq!(
        last_seen(volna_ivan).await,
        Some(NOW + SignedDuration::from_mins(6))
    );
    assert_eq!(last_seen(dynamo_ivan).await, None);

    let forged = ClientAppFixture::profile(&account, dynamo, volna_ivan);
    touch(&forged, &mut conn, NOW + SignedDuration::from_hours(1))
        .await
        .unwrap();
    assert_eq!(
        last_seen(volna_ivan).await,
        Some(NOW + SignedDuration::from_mins(6))
    );
}

/// Организация с кабинетом, подключённый Иван в группе с 01.12.2029 и аккаунт мамы.
async fn enrolled() -> (ClientAppFixture, OrgId, ClientId, ClientAccountCtx) {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    let ivan = fixture.client(org, MOM, Some("CONNECTED"), "Иван").await;
    let group = fixture.group(org, "Дети").await;
    fixture.enroll(group, ivan, date(2029, 12, 1), None).await;
    let account = fixture.account(MOM).await;
    (fixture, org, ivan, account)
}

/// Группа клиента [client_id].
async fn group_of(fixture: &ClientAppFixture, client_id: ClientId) -> athletica_core::ids::GroupId {
    sqlx::query_scalar("SELECT group_id FROM enrollments WHERE client_id = $1")
        .bind(client_id)
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap()
}

/// Предупреждения клиента [client_id]: момент создания и отмены.
async fn notices_of(
    fixture: &ClientAppFixture,
    client_id: ClientId,
) -> Vec<(Timestamp, Option<Timestamp>)> {
    let rows: Vec<(jiff_sqlx::Timestamp, Option<jiff_sqlx::Timestamp>)> = sqlx::query_as(
        "SELECT created_at, cancelled_at FROM client_app_absence_notices WHERE client_id = $1 ORDER BY created_at",
    )
    .bind(client_id)
    .fetch_all(&fixture.db.pool)
    .await
    .unwrap();
    rows.into_iter()
        .map(|(created, cancelled)| (created.to_jiff(), cancelled.map(|it| it.to_jiff())))
        .collect()
}

#[tokio::test]
async fn absence_notice_cancel_keeps_history_and_repeat_creates_new() {
    let (fixture, org, ivan, account) = enrolled().await;
    let group = group_of(&fixture, ivan).await;
    let session = fixture
        .session(group, date(2030, 1, 7), time(10, 0, 0, 0), "scheduled")
        .await;
    let profile = ClientAppFixture::profile(&account, org, ivan);
    let later = NOW + SignedDuration::from_mins(30);

    let mut tx = fixture.db.pool.begin().await.unwrap();
    notices::notify(&profile, &mut tx, session, NOW)
        .await
        .unwrap();
    notices::notify(&profile, &mut tx, session, NOW)
        .await
        .unwrap();
    notices::cancel(&profile, &mut tx, session, later)
        .await
        .unwrap();
    notices::notify(&profile, &mut tx, session, later)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(
        notices_of(&fixture, ivan).await,
        vec![(NOW, Some(later)), (later, None)]
    );
    assert_no_events(&fixture).await;
}

#[tokio::test]
async fn absence_notice_rules_closed_foreign_session_and_forged_client() {
    let (fixture, org, ivan, account) = enrolled().await;
    let group = group_of(&fixture, ivan).await;
    let cancelled = fixture
        .session(group, date(2030, 1, 7), time(10, 0, 0, 0), "cancelled")
        .await;
    let started = fixture
        .session(group, date(2030, 1, 7), time(8, 30, 0, 0), "scheduled")
        .await;
    let other = fixture.group(org, "Чужая").await;
    let foreign = fixture
        .session(other, date(2030, 1, 7), time(10, 0, 0, 0), "scheduled")
        .await;
    let guest = fixture
        .session(other, date(2030, 1, 8), time(10, 0, 0, 0), "scheduled")
        .await;
    fixture.mark(guest, ivan, "one_time", None).await;
    let stranger = fixture
        .client(org, "+7 999 000-00-00", Some("CONNECTED"), "Чужой")
        .await;
    fixture
        .enroll(group, stranger, date(2029, 12, 1), None)
        .await;
    let open = fixture
        .session(group, date(2030, 1, 8), time(10, 0, 0, 0), "scheduled")
        .await;
    let profile = ClientAppFixture::profile(&account, org, ivan);
    let forged = ClientAppFixture::profile(&account, org, stranger);
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let mut attempt = async |profile, session: SessionId| {
        code(notices::notify(profile, &mut conn, session, NOW).await)
    };

    assert_eq!(
        attempt(&profile, cancelled).await,
        "CLIENT_APP_ABSENCE_NOTICE_CLOSED"
    );
    assert_eq!(
        attempt(&profile, started).await,
        "CLIENT_APP_ABSENCE_NOTICE_CLOSED"
    );
    assert_eq!(attempt(&profile, foreign).await, "SESSION_NOT_FOUND");
    assert_eq!(
        attempt(&profile, SessionId::generate()).await,
        "SESSION_NOT_FOUND"
    );
    assert_eq!(attempt(&forged, open).await, "CLIENT_NOT_FOUND");
    assert_eq!(
        notices_of(&fixture, stranger).await,
        Vec::<(Timestamp, Option<Timestamp>)>::new()
    );
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    notices::notify(&profile, &mut conn, guest, NOW)
        .await
        .unwrap();
    assert_eq!(notices_of(&fixture, ivan).await, vec![(NOW, None)]);
}

/// Файл справки в хранилище организации [org_id].
fn stored(org_id: OrgId) -> StoredUpload {
    let id = UploadId::generate();
    StoredUpload {
        id,
        org_id,
        object_key: format!("{org_id}/{id}"),
        original_name: "photo.jpg".into(),
        content_type: "image/jpeg".into(),
        size_bytes: 4,
    }
}

#[tokio::test]
async fn client_upload_puts_certificate_on_review_with_single_open_task() {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    fixture.owner(org).await;
    let ivan = fixture.client(org, MOM, Some("CONNECTED"), "Иван").await;
    let account = fixture.account(MOM).await;
    let profile = ClientAppFixture::profile(&account, org, ivan);
    let upload = async |file: &StoredUpload| {
        let mut tx = fixture.db.pool.begin().await.unwrap();
        medical_certificates::ensure_client_upload_enabled(&profile, &mut tx).await?;
        medical_certificates::accept_client_upload(&profile, &mut tx, file, NOW).await?;
        tx.commit().await.unwrap();
        Ok::<_, AppError>(())
    };
    let pending = async || -> Option<UploadId> {
        sqlx::query_scalar(
            "SELECT pending_upload_id FROM client_medical_certificates WHERE client_id = $1",
        )
        .bind(ivan)
        .fetch_optional(&fixture.db.pool)
        .await
        .unwrap()
        .flatten()
    };
    let task_statuses = async || -> Vec<String> {
        sqlx::query_scalar("SELECT status FROM tasks WHERE client_id = $1 ORDER BY status")
            .bind(ivan)
            .fetch_all(&fixture.db.pool)
            .await
            .unwrap()
    };

    assert_eq!(
        code(upload(&stored(org)).await),
        "MEDICAL_CERTIFICATES_DISABLED"
    );
    assert_eq!(pending().await, None);
    sqlx::query("INSERT INTO medical_certificate_settings (org_id, enabled) VALUES ($1, true)")
        .bind(org)
        .execute(&fixture.db.pool)
        .await
        .unwrap();

    let first = stored(org);
    upload(&first).await.unwrap();
    assert_eq!(pending().await, Some(first.id));
    assert_eq!(task_statuses().await, vec!["PENDING"]);
    let author: (bool, Option<uuid::Uuid>) = sqlx::query_as(
        "SELECT uploaded_by IS NULL, uploaded_by_client_account FROM uploads WHERE id = $1",
    )
    .bind(first.id)
    .fetch_one(&fixture.db.pool)
    .await
    .unwrap();
    assert_eq!(author, (true, Some(account.account_id.0)));

    let second = stored(org);
    upload(&second).await.unwrap();
    assert_eq!(pending().await, Some(second.id));
    assert_eq!(task_statuses().await, vec!["PENDING"]);

    sqlx::query(
        "UPDATE tasks SET status = 'COMPLETED', completed_at = TIMESTAMPTZ '2030-01-07 09:00:00Z'",
    )
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    upload(&stored(org)).await.unwrap();
    assert_eq!(task_statuses().await, vec!["COMPLETED", "PENDING"]);
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM client_docs WHERE client_id = $1",
            ivan.0
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &fixture,
            "SELECT count(*) FROM audit_logs WHERE org_id = $1",
            org.0
        )
        .await,
        0
    );
    assert_no_events(&fixture).await;

    let mut tx = fixture.db.pool.begin().await.unwrap();
    medical_certificates::ensure_client_upload_enabled(&profile, &mut tx)
        .await
        .unwrap();
    sqlx::query("UPDATE client_app_access SET status = 'DISABLED' WHERE client_id = $1")
        .bind(ivan)
        .execute(&mut *tx)
        .await
        .unwrap();
    let late = stored(org);
    assert_eq!(
        code(medical_certificates::accept_client_upload(&profile, &mut tx, &late, NOW).await),
        "CLIENT_NOT_FOUND"
    );
}
