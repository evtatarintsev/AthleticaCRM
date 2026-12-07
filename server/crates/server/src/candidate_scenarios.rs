//! Общий набор сценариев подбора абонемента (`DebitCandidateScenariosTest`): каждый прогоняется на
//! `domain::memberships::debit_candidate` и на предпросмотре `read::attendance::debit_preview` — страховка от
//! расхождения обвязки вокруг общего правила `athletica_core::subscription::candidate_condition`. «Сегодня» —
//! фиксированная дата: предпросмотр получает момент `now` параметром.

use api::generated::models::{DebitFreezeSchema, ParticipantDebitStateSchema};
use athletica_core::auth::Actor;
use athletica_core::enums::CloseMode;
use athletica_core::ids::{ClientId, SessionId};
use athletica_core::time::LocalDate;
use domain::memberships::{self, Activation};
use domain::testing::{Issue, MembershipFixture};
use jiff::ToSpan;
use jiff::civil::{Date, date};
use jiff_sqlx::ToSqlx;

/// «Сегодня» сценариев.
const TODAY: Date = date(2026, 10, 16);

/// Число сценариев.
const SCENARIOS: usize = 14;

/// Дата через [n] дней от «сегодня» (отрицательное — раньше).
fn days(n: i32) -> Date {
    TODAY.checked_add(n.days()).unwrap()
}

/// Выдаёт абонемент [name] клиенту [client] в день [issued_on] с изменением условий [change].
async fn issue(
    f: &MembershipFixture,
    client: ClientId,
    name: &str,
    issued_on: Date,
    change: impl FnOnce(&mut Issue),
) -> memberships::Membership {
    let mut issue = Issue {
        name: name.into(),
        issued_on,
        ..Issue::default()
    };
    change(&mut issue);
    f.issue(client, issue).await.unwrap()
}

/// Сценарий [n]: выдаёт абонементы клиенту [client]; возвращает название, ожидаемый абонемент и дату занятия.
async fn scenario(
    f: &MembershipFixture,
    client: ClientId,
    n: usize,
) -> (&'static str, Option<&'static str>, Date) {
    let id = |it: memberships::Membership| it.terms().id;
    match n {
        0 => {
            let late = id(issue(f, client, "Поздний", TODAY, |_| ()).await);
            let early = id(issue(f, client, "Ранний", TODAY, |_| ()).await);
            f.set_term(late, days(-5), days(40)).await.unwrap();
            f.set_term(early, days(-5), days(9)).await.unwrap();
            ("приоритет более раннего окончания", Some("Ранний"), TODAY)
        }
        1 => {
            issue(
                f,
                client,
                "Первое посещение",
                days(-3),
                |it| {
                    it.activation = Activation::OnFirstVisit(None);
                },
            )
            .await;
            issue(f, client, "Активный", TODAY, |_| ()).await;
            (
                "активный приоритетнее неактивированного",
                Some("Активный"),
                TODAY,
            )
        }
        2 => {
            let active = id(issue(f, client, "Активный", TODAY, |_| ()).await);
            f.set_term(active, days(1), days(30)).await.unwrap();
            ("дата занятия вне срока", None, TODAY)
        }
        3 => {
            let active = id(issue(f, client, "Исчерпан", TODAY, |_| ()).await);
            f.set_remaining(active, 0).await.unwrap();
            ("исчерпанный не подбирается", None, TODAY)
        }
        4 => {
            issue(f, client, "Первое", TODAY, |it| {
                it.activation = Activation::OnFirstVisit(None);
            })
            .await;
            ("первое посещение до даты выдачи", None, days(-2))
        }
        5 => {
            issue(f, client, "Первое", days(-5), |it| {
                it.activation = Activation::OnFirstVisit(Some(days(-1)));
            })
            .await;
            ("первое посещение после крайней даты", None, TODAY)
        }
        6 => {
            issue(f, client, "Первое", days(-5), |it| {
                it.activation = Activation::OnFirstVisit(None);
            })
            .await;
            ("первое посещение подбирается", Some("Первое"), days(-2))
        }
        7 => {
            let closed = id(issue(f, client, "Закрыт", days(-40), |it| {
                it.close_mode = CloseMode::OnExpiry;
            })
            .await);
            sqlx::query(
                "UPDATE memberships SET state = 'CLOSED', closed_on = $1, close_reason = 'EXPIRY' WHERE id = $2",
            )
            .bind(days(-1).to_sqlx())
            .bind(closed)
            .execute(&f.db.pool)
            .await
            .unwrap();
            ("закрытый по сроку при позднем проведении", None, days(-10))
        }
        8 => {
            let on_date = id(issue(f, client, "С даты", days(-1), |it| {
                it.activation = Activation::OnDate(days(1));
            })
            .await);
            sqlx::query("UPDATE memberships SET activate_on = $1 WHERE id = $2")
                .bind(TODAY.to_sqlx())
                .bind(on_date)
                .execute(&f.db.pool)
                .await
                .unwrap();
            (
                "с даты, наступившей сегодня, до фоновой активации",
                Some("С даты"),
                TODAY,
            )
        }
        9 => {
            issue(f, client, "С даты", TODAY, |it| {
                it.activation = Activation::OnDate(days(5));
            })
            .await;
            ("будущая дата активации не подбирается", None, days(5))
        }
        10 => {
            let other = f.group("Взрослые").await.unwrap();
            issue(f, client, "Взрослые", TODAY, |it| {
                it.group_ids = Some(vec![other]);
            })
            .await;
            ("занятие чужой группы", None, TODAY)
        }
        11 => {
            let frozen = id(issue(f, client, "Замороженный", TODAY, |_| ()).await);
            let plain = id(issue(f, client, "Обычный", TODAY, |_| ()).await);
            f.set_term(frozen, days(-5), days(9)).await.unwrap();
            f.set_term(plain, days(-5), days(40)).await.unwrap();
            f.set_freeze(frozen, TODAY, days(3)).await.unwrap();
            (
                "незамороженный приоритетнее замороженного на дату занятия",
                Some("Обычный"),
                days(1),
            )
        }
        12 => {
            let frozen = id(issue(f, client, "Замороженный", TODAY, |_| ()).await);
            let plain = id(issue(f, client, "Обычный", TODAY, |_| ()).await);
            f.set_term(frozen, days(-5), days(9)).await.unwrap();
            f.set_term(plain, days(-5), days(40)).await.unwrap();
            f.set_freeze(frozen, days(2), days(3)).await.unwrap();
            (
                "заморозка вне даты занятия не меняет порядок",
                Some("Замороженный"),
                TODAY,
            )
        }
        13 => {
            let frozen = id(issue(f, client, "Замороженный", TODAY, |_| ()).await);
            f.set_freeze(frozen, TODAY, days(3)).await.unwrap();
            (
                "замороженный — единственный кандидат",
                Some("Замороженный"),
                days(1),
            )
        }
        _ => unreachable!("сценария {n} нет"),
    }
}

/// Состояние списания клиента [client] в предпросмотре занятия [session].
async fn preview(
    f: &MembershipFixture,
    session: SessionId,
    client: ClientId,
) -> ParticipantDebitStateSchema {
    let mut conn = f.db.pool.acquire().await.unwrap();
    read::attendance::debit_preview(
        &f.ctx,
        &mut conn,
        session,
        MembershipFixture::noon(TODAY).unwrap(),
    )
    .await
    .unwrap()
    .participants
    .into_iter()
    .find(|it| it.client_id == client)
    .unwrap()
    .debit
}

#[tokio::test]
async fn scenarios_on_debit() {
    let f = MembershipFixture::new().await.unwrap();
    for n in 0..SCENARIOS {
        let client = f.client().await.unwrap();
        let (name, expected, session_date) = scenario(&f, client, n).await;
        let mut tx = f.db.pool.begin().await.unwrap();
        let picked = memberships::debit_candidate(
            Actor::System(&f.system),
            &mut tx,
            client,
            f.group_id,
            session_date,
            TODAY,
        )
        .await
        .unwrap()
        .map(|it| it.terms().name.clone());
        assert_eq!(picked.as_deref(), expected, "{name}");
    }
}

#[tokio::test]
async fn same_scenarios_on_preview() {
    let f = MembershipFixture::new().await.unwrap();
    for n in 0..SCENARIOS {
        let client = f.client().await.unwrap();
        let (name, expected, session_date) = scenario(&f, client, n).await;
        let session = f
            .session_in(f.group_id, session_date, "scheduled")
            .await
            .unwrap();
        f.mark(session, client, None).await.unwrap();
        let picked = match preview(&f, session, client).await {
            ParticipantDebitStateSchema::WillDebit(it) => Some(it.membership.name),
            ParticipantDebitStateSchema::NoMembership(_) => None,
            other => panic!("{name}: неожиданное состояние {other:?}"),
        };
        assert_eq!(picked.as_deref(), expected, "{name}");
    }
}

#[tokio::test]
async fn preview_shows_freeze_when_session_is_inside_it() {
    let f = MembershipFixture::new().await.unwrap();
    let client = f.client().await.unwrap();
    let frozen = issue(&f, client, "Замороженный", TODAY, |_| ()).await;
    f.set_freeze(frozen.terms().id, TODAY, days(3))
        .await
        .unwrap();
    let inside = f
        .session_in(f.group_id, days(1), "scheduled")
        .await
        .unwrap();
    let after = f
        .session_in(f.group_id, days(5), "scheduled")
        .await
        .unwrap();
    f.mark(inside, client, None).await.unwrap();
    f.mark(after, client, None).await.unwrap();

    let freeze_of = async |session| match preview(&f, session, client).await {
        ParticipantDebitStateSchema::WillDebit(it) => it.freeze,
        other => panic!("неожиданное состояние {other:?}"),
    };

    assert_eq!(
        freeze_of(inside).await,
        Some(DebitFreezeSchema {
            end_date: LocalDate(days(3)),
            reason: "отпуск".into(),
        })
    );
    assert_eq!(freeze_of(after).await, None);
}
