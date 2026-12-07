//! DB-тесты проекций кабинета клиента — аналог Kotlin `ClientAppViewsTest`, `ClientAppScheduleViewTest`,
//! `ClientAppVisitsViewTest`, `ClientAppMembershipsViewTest` и `ClientAppMedicalCertificateViewTest`. Контекст
//! профиля здесь не проверяется при сборке (как подделанный), поэтому каждый отказ — проверка доступа в SQL
//! самой проекции.
#![allow(clippy::unwrap_used, reason = "тесты")]

use athletica_core::ids::ClientAppSessionId;
use athletica_core::testing::clientapp::{ClientAppFixture, MOM, MOM_DIGITS};
use jiff::civil::{Date, date, time};
use serde_json::json;

use super::*;

/// «Сейчас» тестов: понедельник 07.01.2030, 09:00 UTC.
const NOW: Timestamp = Timestamp::constant(1_894_006_800, 0);

/// Понедельник теста.
const MONDAY: Date = date(2030, 1, 7);

/// Код ошибки или `OK` каждой проекции профиля [profile]: главная, баланс, абонементы, расписание, посещения, справка.
async fn codes(fixture: &ClientAppFixture, profile: &ClientProfileCtx) -> Vec<String> {
    fn code<T>(result: Result<T, AppError>) -> String {
        result.map_or_else(|err| err.code().to_owned(), |_| "OK".to_owned())
    }
    let mut conn = fixture.db.pool.acquire().await.unwrap();
    vec![
        code(home(profile, &mut conn).await),
        code(balance(profile, &mut conn).await),
        code(memberships(profile, &mut conn, NOW).await),
        code(schedule(profile, &mut conn, None, NOW).await),
        code(visits(profile, &mut conn, None, NOW).await),
        code(medical_certificate(profile, &mut conn, NOW).await),
    ]
}

/// Все проекции отвечают `CLIENT_NOT_FOUND`.
fn not_found() -> Vec<String> {
    vec!["CLIENT_NOT_FOUND".to_owned(); 6]
}

#[tokio::test]
async fn invitation_has_client_count_without_names() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    fixture
        .client(dynamo, MOM, Some("INVITED"), "Иван Петров")
        .await;
    fixture
        .client(
            dynamo,
            "8 (903) 123-45-67",
            Some("INVITED"),
            "Мария Петрова",
        )
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = invitations(&account, &mut conn).await.unwrap();

    assert_eq!(
        serde_json::to_value(&response).unwrap(),
        json!({"invitations": [
            {"orgId": dynamo, "orgName": "Динамо", "invitedAt": "2030-01-01T00:00:00Z", "clientCount": 2},
        ]})
    );
}

#[tokio::test]
async fn no_invitation_without_invited_access_or_cabinet() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    fixture.client(dynamo, MOM, None, "Иван").await;
    let volna = fixture.org("Волна", false).await;
    fixture.client(volna, MOM, Some("INVITED"), "Иван").await;
    let spartak = fixture.org("Спартак", true).await;
    fixture.client(spartak, MOM, Some("NOT_ME"), "Иван").await;
    let other = fixture.org("Чужая", true).await;
    fixture
        .client(other, "+7 999 000-00-00", Some("INVITED"), "Иван")
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = invitations(&account, &mut conn).await.unwrap();

    assert!(response.invitations.is_empty());
}

#[tokio::test]
async fn account_sees_connected_profiles_of_several_orgs_and_invitations_count() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let maria = fixture
        .client(dynamo, MOM, Some("CONNECTED"), "Мария")
        .await;
    fixture.client(dynamo, MOM, Some("DISABLED"), "Павел").await;
    let archived = fixture.client(dynamo, MOM, Some("CONNECTED"), "Олег").await;
    sqlx::query("UPDATE clients SET state = 'ARCHIVED' WHERE id = $1")
        .bind(archived)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    let spartak = fixture.org("Спартак", true).await;
    let petr = fixture
        .client(spartak, MOM, Some("CONNECTED"), "Пётр")
        .await;
    let volna = fixture.org("Волна", true).await;
    fixture.client(volna, MOM, Some("INVITED"), "Пётр").await;
    fixture
        .client(volna, "+7 999 000-00-00", Some("CONNECTED"), "Чужой")
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let first = profiles(&account, &mut conn).await.unwrap();
    let new_browser = ClientAccountCtx {
        session_id: athletica_core::ids::ClientAppSessionId::generate(),
        ..account
    };
    let again = profiles(&new_browser, &mut conn).await.unwrap();

    assert_eq!(
        serde_json::to_value(&first).unwrap(),
        json!({"profiles": [
            {"orgId": dynamo, "orgName": "Динамо", "clientId": ivan, "clientName": "Иван"},
            {"orgId": dynamo, "orgName": "Динамо", "clientId": maria, "clientName": "Мария"},
            {"orgId": spartak, "orgName": "Спартак", "clientId": petr, "clientName": "Пётр"},
        ], "newInvitations": 1})
    );
    assert_eq!(first, again);
}

#[tokio::test]
async fn no_profiles_is_empty_list_and_zero_invitations() {
    let fixture = ClientAppFixture::new().await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = profiles(&account, &mut conn).await.unwrap();

    assert_eq!(
        serde_json::to_value(&response).unwrap(),
        json!({"profiles": [], "newInvitations": 0})
    );
}

#[tokio::test]
async fn home_greets_client_by_connected_access() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture
        .client(dynamo, MOM, Some("CONNECTED"), "Иван Петров")
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = home(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
    )
    .await
    .unwrap();

    assert_eq!(
        serde_json::to_value(&response).unwrap(),
        json!({"clientName": "Иван Петров", "orgName": "Динамо"})
    );
}

#[tokio::test]
async fn every_view_checks_connected_access_in_sql() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let own = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let stranger = fixture
        .client(dynamo, "+7 999 000-00-00", Some("CONNECTED"), "Чужой")
        .await;
    let invited = fixture.client(dynamo, MOM, Some("INVITED"), "Мария").await;
    let disabled = fixture.client(dynamo, MOM, Some("DISABLED"), "Павел").await;
    let not_me = fixture.client(dynamo, MOM, Some("NOT_ME"), "Олег").await;
    let volna = fixture.org("Волна", true).await;
    let foreign = fixture.client(volna, MOM, Some("CONNECTED"), "Пётр").await;
    let account = fixture.account(MOM).await;
    let profile = |org, client| ClientAppFixture::profile(&account, org, client);

    assert_eq!(codes(&fixture, &profile(dynamo, own)).await, vec!["OK"; 6]);
    assert_eq!(
        codes(&fixture, &profile(volna, foreign)).await,
        vec!["OK"; 6]
    );
    for client in [
        stranger,
        invited,
        disabled,
        not_me,
        foreign,
        ClientId::generate(),
    ] {
        assert_eq!(codes(&fixture, &profile(dynamo, client)).await, not_found());
    }
    assert_eq!(codes(&fixture, &profile(volna, own)).await, not_found());

    sqlx::query("UPDATE clients SET state = 'ARCHIVED' WHERE id = $1")
        .bind(own)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    assert_eq!(codes(&fixture, &profile(dynamo, own)).await, not_found());

    sqlx::query("UPDATE clients SET state = 'ACTIVE' WHERE id = $1")
        .bind(own)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE organizations SET client_app_enabled = false WHERE id = $1")
        .bind(dynamo)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    assert_eq!(codes(&fixture, &profile(dynamo, own)).await, not_found());

    sqlx::query(
        "UPDATE client_app_accounts SET phone_digits = NULL, deleted_at = TIMESTAMPTZ '2030-01-07 09:00:00Z' WHERE id = $1",
    )
    .bind(account.account_id)
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    assert_eq!(codes(&fixture, &profile(volna, foreign)).await, not_found());
}

#[tokio::test]
async fn balance_shows_adjustment_kind_and_amount_without_comment() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    sqlx::query(
        "WITH adj AS (INSERT INTO ledger_accounts (org_id, kind) VALUES ($1, 'adjustment') RETURNING id),
              adv AS (INSERT INTO ledger_accounts (org_id, kind, client_id) VALUES ($1, 'advance', $2) RETURNING id),
              t AS (INSERT INTO ledger_transactions (org_id, kind, occurred_on, comment)
                    VALUES ($1, 'adjustment', DATE '2030-01-05', 'компенсация за отмену') RETURNING id)
         INSERT INTO ledger_postings (transaction_id, account_id, amount)
         SELECT t.id, adv.id, -500 FROM t, adv UNION ALL SELECT t.id, adj.id, 500 FROM t, adj",
    )
    .bind(dynamo)
    .bind(ivan)
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = balance(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
    )
    .await
    .unwrap();

    let value = serde_json::to_value(&response).unwrap();
    assert_eq!(
        value["balance"],
        json!({"minorUnits": 50_000, "currency": "RUB"})
    );
    assert_eq!(value["unpaidSessions"], json!(0));
    assert_eq!(
        value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|it| (
                it["kind"].clone(),
                it["occurredOn"].clone(),
                it["amount"]["minorUnits"].clone()
            ))
            .collect::<Vec<_>>(),
        vec![(json!("ADJUSTMENT"), json!("2030-01-05"), json!(50_000))]
    );
    assert!(!value.to_string().contains("компенсация"));
}

#[tokio::test]
async fn schedule_week_has_own_group_and_one_time_sessions_only() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let group = fixture.group(dynamo, "Дети").await;
    let other = fixture.group(dynamo, "Чужая").await;
    fixture.enroll(group, ivan, date(2029, 12, 1), None).await;
    let own = fixture
        .session(group, MONDAY, time(10, 0, 0, 0), "scheduled")
        .await;
    fixture
        .session(other, date(2030, 1, 8), time(10, 0, 0, 0), "scheduled")
        .await;
    let guest = fixture
        .session(other, date(2030, 1, 9), time(10, 0, 0, 0), "scheduled")
        .await;
    fixture.mark(guest, ivan, "one_time", None).await;
    let next_week = fixture
        .session(group, date(2030, 1, 14), time(10, 0, 0, 0), "scheduled")
        .await;
    let account = fixture.account(MOM).await;
    let profile = ClientAppFixture::profile(&account, dynamo, ivan);

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let week = schedule(&profile, &mut conn, None, NOW).await.unwrap();
    let later = schedule(&profile, &mut conn, Some(date(2030, 1, 16)), NOW)
        .await
        .unwrap();

    assert_eq!(week.week_start.0, MONDAY);
    assert_eq!(week.today.0, MONDAY);
    assert_eq!(
        week.sessions
            .iter()
            .map(|it| it.session_id)
            .collect::<Vec<_>>(),
        vec![own, guest]
    );
    assert_eq!(week.sessions[1].group_name.as_deref(), Some("Чужая"));
    assert_eq!(week.next.map(|it| it.session_id), Some(own));
    assert_eq!(
        later
            .sessions
            .iter()
            .map(|it| it.session_id)
            .collect::<Vec<_>>(),
        vec![next_week]
    );
}

#[tokio::test]
async fn schedule_without_active_enrollment_is_empty() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let group = fixture.group(dynamo, "Дети").await;
    fixture
        .enroll(group, ivan, date(2029, 12, 1), Some(date(2030, 1, 6)))
        .await;
    fixture
        .session(group, MONDAY, time(10, 0, 0, 0), "scheduled")
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let week = schedule(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
        None,
        NOW,
    )
    .await
    .unwrap();

    assert!(week.sessions.is_empty());
    assert!(week.next.is_none());
}

#[tokio::test]
async fn visits_of_month_and_planned_dates_without_other_clients_marks() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let maria = fixture
        .client(dynamo, "+7 999 000-00-00", Some("CONNECTED"), "Мария")
        .await;
    let group = fixture.group(dynamo, "Дети").await;
    let at = time(10, 0, 0, 0);
    let present = fixture
        .session(group, date(2030, 1, 3), at, "completed")
        .await;
    fixture
        .mark(present, ivan, "regular", Some("present"))
        .await;
    let absent = fixture
        .session(group, date(2030, 1, 4), at, "completed")
        .await;
    fixture.mark(absent, ivan, "regular", Some("absent")).await;
    fixture
        .mark(absent, maria, "regular", Some("present"))
        .await;
    let unmarked = fixture
        .session(group, date(2030, 1, 5), at, "completed")
        .await;
    fixture.mark(unmarked, ivan, "regular", None).await;
    let planned = fixture.session(group, MONDAY, at, "scheduled").await;
    fixture.mark(planned, ivan, "regular", None).await;
    let cancelled = fixture
        .session(group, date(2030, 1, 9), at, "cancelled")
        .await;
    fixture.mark(cancelled, ivan, "regular", None).await;
    let december = fixture
        .session(group, date(2029, 12, 31), at, "completed")
        .await;
    fixture
        .mark(december, ivan, "regular", Some("present"))
        .await;
    let account = fixture.account(MOM).await;
    let profile = ClientAppFixture::profile(&account, dynamo, ivan);

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let month = visits(&profile, &mut conn, None, NOW).await.unwrap();
    let previous = visits(&profile, &mut conn, Some(date(2029, 12, 5)), NOW)
        .await
        .unwrap();

    let value = serde_json::to_value(&month).unwrap();
    assert_eq!(value["monthStart"], json!("2030-01-01"));
    assert_eq!(
        value["visits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|it| (it["sessionId"].clone(), it["presence"].clone()))
            .collect::<Vec<_>>(),
        vec![
            (json!(present), json!("PRESENT")),
            (json!(absent), json!("ABSENT"))
        ]
    );
    assert_eq!(value["presentCount"], json!(1));
    assert_eq!(value["planned"], json!(["2030-01-07"]));
    assert_eq!(
        previous
            .visits
            .iter()
            .map(|it| it.session_id)
            .collect::<Vec<_>>(),
        vec![december]
    );
}

/// Действующий абонемент [name] клиента [client_id] организации [org_id] на 8 занятий с остатком 5.
async fn membership(
    fixture: &ClientAppFixture,
    org_id: OrgId,
    client_id: ClientId,
    name: &str,
) -> MembershipId {
    sqlx::query_scalar(
        "WITH s AS (
             INSERT INTO sales (org_id, client_id, sold_on) VALUES ($1, $2, DATE '2030-01-01') RETURNING id),
         i AS (
             INSERT INTO sale_items (sale_id, kind, name, quantity, unit_price, amount)
             SELECT id, 'membership', $3, 1, 0, 0 FROM s RETURNING id)
         INSERT INTO memberships (org_id, client_id, name, state, activation_mode, duration_value, duration_unit,
                                  close_mode, issued_on, sale_item_id, start_date, end_date, sessions_total,
                                  sessions_remaining)
         SELECT $1, $2, $3, 'ACTIVE', 'IMMEDIATE', 1, 'MONTH', 'MANUAL', DATE '2030-01-01', i.id,
                DATE '2030-01-01', DATE '2030-01-31', 8, 5
         FROM i RETURNING id",
    )
    .bind(org_id)
    .bind(client_id)
    .bind(name)
    .fetch_one(&fixture.db.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn memberships_of_own_client_only() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let maria = fixture
        .client(dynamo, "+7 999 000-00-00", Some("CONNECTED"), "Мария")
        .await;
    let own = membership(&fixture, dynamo, ivan, "8 занятий").await;
    membership(&fixture, dynamo, maria, "Чужой").await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = memberships(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
        NOW,
    )
    .await
    .unwrap();
    let foreign = memberships(
        &ClientAppFixture::profile(&account, dynamo, maria),
        &mut conn,
        NOW,
    )
    .await
    .unwrap_err();

    let value = serde_json::to_value(&response).unwrap();
    let only = &value["memberships"].as_array().unwrap()[..];
    assert_eq!(only.len(), 1);
    assert_eq!(only[0]["id"], json!(own));
    assert_eq!(only[0]["state"], json!("ACTIVE"));
    assert_eq!(only[0]["sessionsRemaining"], json!(5));
    assert_eq!(foreign.code(), "CLIENT_NOT_FOUND");
}

#[tokio::test]
async fn medical_certificate_of_own_client_and_none_when_setting_is_off() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    sqlx::query("INSERT INTO client_medical_certificates (client_id, org_id, valid_until) VALUES ($1, $2, '2030-02-10')")
        .bind(ivan)
        .bind(dynamo)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    let account = fixture.account(MOM).await;
    let profile = ClientAppFixture::profile(&account, dynamo, ivan);
    let mut conn = fixture.db.pool.acquire().await.unwrap();

    assert!(
        medical_certificate(&profile, &mut conn, NOW)
            .await
            .unwrap()
            .is_none()
    );

    sqlx::query("INSERT INTO medical_certificate_settings (org_id, enabled) VALUES ($1, true)")
        .bind(dynamo)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    let row = medical_certificate(&profile, &mut conn, NOW)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&row.state).unwrap(),
        json!({"type": "valid", "until": "2030-02-10", "expiringSoon": false})
    );
    assert!(row.document.is_none() && row.pending.is_none());
}

#[tokio::test]
async fn schedule_shows_moved_session_with_slot_time_and_cancelled_one() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let group = fixture.group(dynamo, "Дети").await;
    fixture.enroll(group, ivan, date(2029, 12, 1), None).await;
    let moved = fixture
        .session(group, date(2030, 1, 8), time(11, 0, 0, 0), "scheduled")
        .await;
    sqlx::query(
        "WITH slot AS (
             INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
             SELECT org_id, group_id, 'TUESDAY', '10:00', '11:00', hall_id, '[2029-12-01,)' FROM sessions WHERE id = $1
             RETURNING id)
         UPDATE sessions SET is_rescheduled = true, origin_slot_id = (SELECT id FROM slot), origin_date = DATE '2030-01-08'
         WHERE id = $1",
    )
    .bind(moved)
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    let cancelled = fixture
        .session(group, date(2030, 1, 10), time(10, 0, 0, 0), "cancelled")
        .await;
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let week = schedule(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
        None,
        NOW,
    )
    .await
    .unwrap();

    assert_eq!(
        week.sessions
            .iter()
            .map(|it| it.session_id)
            .collect::<Vec<_>>(),
        vec![moved, cancelled]
    );
    assert_eq!(
        serde_json::to_value(&week.sessions[0].moved_from).unwrap(),
        json!({"date": "2030-01-08", "startTime": "10:00"})
    );
    assert_eq!(week.sessions[1].status, SessionStatus::Cancelled);
    assert!(week.sessions[1].moved_from.is_none());
    assert_eq!(week.next.map(|it| it.session_id), Some(moved));
}

/// Меняет абонемент [id] запросом [sql] (`$1` — абонемент).
async fn update_membership(fixture: &ClientAppFixture, id: MembershipId, sql: &str) {
    sqlx::query(sql)
        .bind(id)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn memberships_derive_ending_ended_freeze_activation_and_order() {
    let fixture = ClientAppFixture::new().await;
    let dynamo = fixture.org("Динамо", true).await;
    let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
    let current = membership(&fixture, dynamo, ivan, "Текущий").await;
    let expired = membership(&fixture, dynamo, ivan, "Срок вышел").await;
    let exhausted = membership(&fixture, dynamo, ivan, "Без занятий").await;
    let next = membership(&fixture, dynamo, ivan, "Следующий").await;
    let closed = membership(&fixture, dynamo, ivan, "Старый").await;
    update_membership(
        &fixture,
        current,
        "UPDATE memberships SET end_date = DATE '2030-01-10', issued_on = DATE '2030-01-05',
                freeze_start = DATE '2030-01-08', freeze_end = DATE '2030-01-09', freeze_reason = 'травма колена'
         WHERE id = $1",
    )
    .await;
    update_membership(
        &fixture,
        expired,
        "UPDATE memberships SET start_date = DATE '2029-12-01', end_date = DATE '2030-01-05',
                issued_on = DATE '2029-12-01'
         WHERE id = $1",
    )
    .await;
    update_membership(
        &fixture,
        exhausted,
        "UPDATE memberships SET sessions_remaining = 0, issued_on = DATE '2029-12-15',
                freeze_start = DATE '2030-01-01', freeze_end = DATE '2030-01-03', freeze_reason = 'отпуск'
         WHERE id = $1",
    )
    .await;
    update_membership(
        &fixture,
        next,
        "UPDATE memberships SET state = 'INACTIVE', start_date = NULL, end_date = NULL, activation_mode = 'ON_DATE',
                activate_on = DATE '2030-01-20', issued_on = DATE '2030-01-06'
         WHERE id = $1",
    )
    .await;
    update_membership(
        &fixture,
        closed,
        "UPDATE memberships SET state = 'CLOSED', closed_on = DATE '2029-12-31', close_reason = 'MANUAL',
                issued_on = DATE '2030-01-07'
         WHERE id = $1",
    )
    .await;
    let group = fixture.group(dynamo, "Дети").await;
    let mut sessions = Vec::new();
    for (day, reversed) in [(3, false), (5, false), (6, true)] {
        let session = fixture
            .session(group, date(2030, 1, day), time(10, 0, 0, 0), "completed")
            .await;
        sqlx::query(
            "INSERT INTO membership_debits (org_id, membership_id, client_id, session_id, kind, reversed_at)
             VALUES ($1, $2, $3, $4, 'REGULAR', CASE WHEN $5 THEN TIMESTAMPTZ '2030-01-06 12:00:00Z' END)",
        )
        .bind(dynamo)
        .bind(current)
        .bind(ivan)
        .bind(session)
        .bind(reversed)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        sessions.push(session);
    }
    let account = fixture.account(MOM).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = memberships(
        &ClientAppFixture::profile(&account, dynamo, ivan),
        &mut conn,
        NOW,
    )
    .await
    .unwrap();

    let value = serde_json::to_value(&response).unwrap();
    assert!(!value.to_string().contains("травма"));
    let all = value["memberships"].as_array().unwrap();
    assert_eq!(
        all.iter().map(|it| it["id"].clone()).collect::<Vec<_>>(),
        vec![
            json!(current),
            json!(exhausted),
            json!(expired),
            json!(next),
            json!(closed)
        ]
    );
    assert_eq!(all[0]["endingSoon"], json!(["BY_DATE"]));
    assert_eq!(all[0]["ended"], json!(false));
    assert_eq!(
        all[0]["freeze"],
        json!({"startDate": "2030-01-08", "endDate": "2030-01-09"})
    );
    assert_eq!(
        all[0]["debits"],
        json!([
            {"sessionId": sessions[1], "sessionDate": "2030-01-05", "groupName": "Дети"},
            {"sessionId": sessions[0], "sessionDate": "2030-01-03", "groupName": "Дети"},
        ])
    );
    assert_eq!(
        (&all[1]["ended"], &all[1]["freeze"]),
        (&json!(true), &json!(null))
    );
    assert_eq!(
        (&all[2]["ended"], &all[2]["endingSoon"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(
        (&all[3]["state"], &all[3]["activateOn"]),
        (&json!("INACTIVE"), &json!("2030-01-20"))
    );
    assert_eq!(
        (&all[4]["state"], &all[4]["closedOn"], &all[4]["activateOn"]),
        (&json!("CLOSED"), &json!("2029-12-31"), &json!(null))
    );
}

/// Сеанс [id] аккаунта [account] с браузером [user_agent] и последней активностью [last_seen].
async fn insert_session(
    fixture: &ClientAppFixture,
    account: &ClientAccountCtx,
    id: ClientAppSessionId,
    user_agent: Option<&str>,
    last_seen: Timestamp,
) {
    sqlx::query(
        "INSERT INTO client_app_sessions (id, account_id, platform, user_agent, ip, created_at, last_seen_at, refresh_jti, rotated_at)
         VALUES ($1, $2, 'WEB', $3, '10.0.0.1', $4, $4, gen_random_uuid(), $4)",
    )
    .bind(id)
    .bind(account.account_id)
    .bind(user_agent)
    .bind(last_seen.to_sqlx())
    .execute(&fixture.db.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn sessions_of_own_account_newest_first_without_stale_and_with_current() {
    let fixture = ClientAppFixture::new().await;
    let account = fixture.account(MOM).await;
    let other = fixture.account("+7 999 000-00-00").await;
    let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
    let hour = jiff::SignedDuration::from_hours(1);
    insert_session(&fixture, &account, account.session_id, Some(chrome), NOW).await;
    let older = ClientAppSessionId::generate();
    insert_session(&fixture, &account, older, None, NOW - hour).await;
    insert_session(
        &fixture,
        &account,
        ClientAppSessionId::generate(),
        None,
        NOW - hour * 48,
    )
    .await;
    insert_session(&fixture, &other, other.session_id, None, NOW).await;

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let response = sessions(&account, &mut conn, NOW - hour * 24)
        .await
        .unwrap();

    assert_eq!(response.phone, MOM_DIGITS);
    assert_eq!(
        response
            .sessions
            .iter()
            .map(|it| (it.id, it.current, it.browser.clone(), it.ip.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                account.session_id,
                true,
                Some("Chrome 120".to_owned()),
                Some("10.0.0.1".to_owned())
            ),
            (older, false, None, Some("10.0.0.1".to_owned())),
        ]
    );
}

#[tokio::test]
async fn deleted_account_has_no_sessions_and_phone() {
    let fixture = ClientAppFixture::new().await;
    let account = fixture.account(MOM).await;
    insert_session(&fixture, &account, account.session_id, None, NOW).await;
    sqlx::query(
        "UPDATE client_app_accounts SET deleted_at = $2, phone_digits = NULL WHERE id = $1",
    )
    .bind(account.account_id)
    .bind(NOW.to_sqlx())
    .execute(&fixture.db.pool)
    .await
    .unwrap();

    let mut conn = fixture.db.pool.acquire().await.unwrap();
    let since = NOW - jiff::SignedDuration::from_hours(1);
    let response = sessions(&account, &mut conn, since).await.unwrap();

    assert_eq!((response.sessions.len(), response.phone.as_str()), (0, ""));
}
