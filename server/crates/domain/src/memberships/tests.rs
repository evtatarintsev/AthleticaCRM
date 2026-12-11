//! DB-тесты абонементов на примерах Kotlin: `DbMembershipsTest`, `DebitReconciliationTest` (без уведомлений),
//! `DebtRepaymentTest` (без задач), `MembershipExtensionTest`, `MembershipFreezeTest` (без планировщика).

use athletica_core::auth::Actor;
use athletica_core::enums::{ActivationReason, CloseMode, CloseReason, UnfreezeReason};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, MembershipId, SessionId, TariffPlanId};
use athletica_core::money::{Currency, Money};
use jiff::civil::{Date, date};
use serde_json::{Value, json};

use super::*;
use crate::attendance::lock_participation;
use crate::testing::{Issue, MembershipFixture};

/// Дата октября 2026.
fn oct(day: i8) -> Date {
    date(2026, 10, day)
}

/// Дата ноября 2026.
fn nov(day: i8) -> Date {
    date(2026, 11, day)
}

/// Дата декабря 2026.
fn dec(day: i8) -> Date {
    date(2026, 12, day)
}

/// «Сегодня» фикстуры Kotlin по умолчанию.
const TODAY: Date = date(2026, 10, 16);

/// Выполняет [$body] в транзакции фикстуры; ошибка — откат, успех — фиксация.
macro_rules! attempt {
    ($f:expr, $tx:ident => $body:expr) => {{
        let mut $tx = $f.db.pool.begin().await.unwrap();
        let result: Result<_, AppError> = async { $body }.await;
        if result.is_ok() {
            $tx.commit().await.unwrap();
        }
        result
    }};
}

mod business_process;

/// Код ошибки результата.
fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
    result.unwrap_err().code().to_owned()
}

/// Активный абонемент или провал теста.
fn active(membership: Membership) -> ActiveMembership {
    match membership {
        Membership::Active(it) => it,
        other => panic!("ожидался активный абонемент: {other:?}"),
    }
}

/// Закрытый абонемент или провал теста.
fn closed(membership: Membership) -> ClosedMembership {
    match membership {
        Membership::Closed(it) => it,
        other => panic!("ожидался закрытый абонемент: {other:?}"),
    }
}

/// Отозванный абонемент или провал теста.
fn revoked(membership: Membership) -> RevokedMembership {
    match membership {
        Membership::Revoked(it) => it,
        other => panic!("ожидался отозванный абонемент: {other:?}"),
    }
}

/// Остаток занятий абонемента.
fn remaining(membership: &Membership) -> Option<i32> {
    membership.terms().sessions_remaining
}

/// Выдача с условиями по умолчанию и изменением [change].
fn issue_with(change: impl FnOnce(&mut Issue)) -> Issue {
    let mut issue = Issue::default();
    change(&mut issue);
    issue
}

/// Абонемент, выданный клиенту [client] по умолчанию.
async fn issued(f: &MembershipFixture, client: ClientId) -> MembershipId {
    f.issue(client, Issue::default()).await.unwrap().terms().id
}

/// Закрывает абонемент [id] от имени сотрудника при «сегодня» [today] (`closeMembership`).
async fn close(f: &MembershipFixture, id: MembershipId, today: Date) -> Result<(), AppError> {
    let actor = Actor::Employee(&f.ctx);
    attempt!(f, tx => {
        by_id(actor, &mut tx, id).await?.close_manually(actor, &mut tx, today).await?;
        Ok(())
    })
}

/// Отзывает абонемент [id] от имени сотрудника (`revokeMembership`).
async fn revoke(f: &MembershipFixture, id: MembershipId) -> Result<(), AppError> {
    let actor = Actor::Employee(&f.ctx);
    attempt!(f, tx => {
        by_id(actor, &mut tx, id).await?.revoke_manually(actor, &mut tx).await?;
        Ok(())
    })
}

/// Замораживает абонемент [id] на [start]..[end] с причиной [reason] при «сегодня» [today] (`freezeMembership`).
async fn freeze(
    f: &MembershipFixture,
    id: MembershipId,
    start: Date,
    end: Date,
    reason: &str,
    today: Date,
) -> Result<(), AppError> {
    let actor = Actor::Employee(&f.ctx);
    attempt!(f, tx => {
        by_id(actor, &mut tx, id).await?.freeze_manually(actor, &mut tx, start, end, reason, today).await?;
        Ok(())
    })
}

/// Размораживает абонемент [id] при «сегодня» [today] (`unfreezeMembership`).
async fn unfreeze(f: &MembershipFixture, id: MembershipId, today: Date) -> Result<(), AppError> {
    let actor = Actor::Employee(&f.ctx);
    attempt!(f, tx => {
        by_id(actor, &mut tx, id).await?.unfreeze_manually(actor, &mut tx, today).await?;
        Ok(())
    })
}

/// Продлевает абонемент [id] до [end] с причиной [reason] при «сегодня» [today] (`extendMembership`).
async fn extend(
    f: &MembershipFixture,
    id: MembershipId,
    end: Date,
    reason: &str,
    today: Date,
) -> Result<(), AppError> {
    let actor = Actor::Employee(&f.ctx);
    attempt!(f, tx => {
        by_id(actor, &mut tx, id).await?.extend_manually(actor, &mut tx, end, reason, today).await?;
        Ok(())
    })
}

/// Гасит долги [sessions] абонемента [id] при «сегодня» [today].
async fn repay(
    f: &MembershipFixture,
    id: MembershipId,
    sessions: &[SessionId],
    today: Date,
) -> Result<(), AppError> {
    attempt!(f, tx => {
        repay_debt(&f.ctx, &mut tx, id, sessions, today).await?;
        Ok(())
    })
}

/// Абонементы клиента [client] от имени сотрудника.
async fn names_for(f: &MembershipFixture, client: ClientId) -> Vec<String> {
    let mut conn = f.db.pool.acquire().await.unwrap();
    for_client(&f.ctx, &mut conn, client)
        .await
        .unwrap()
        .iter()
        .map(|it| it.terms().name.clone())
        .collect()
}

/// Записи аудита абонемента [id]: автор и данные, от старых к новым.
async fn audit_rows(f: &MembershipFixture, id: MembershipId) -> Vec<(String, Value)> {
    sqlx::query_as::<_, (String, Value)>(
        "SELECT username, COALESCE(data, 'null'::jsonb) FROM audit_logs WHERE entity_id = $1 ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(&f.db.pool)
    .await
    .unwrap()
}

/// Проведённое занятие группы фикстуры от [day] с отметкой [presence] клиента [client] и сверкой при «сегодня»
/// [today].
async fn attended(
    f: &MembershipFixture,
    client: ClientId,
    day: Date,
    presence: &str,
    today: Date,
) -> SessionId {
    let session = f.session(day).await.unwrap();
    f.mark(session, client, Some(presence)).await.unwrap();
    f.reconcile(session, client, today).await.unwrap().unwrap();
    session
}

/// Неоплаченные занятия абонемента [id] по SQL `DbUnpaidSessionsView.byMembership`.
async fn unpaid_of(f: &MembershipFixture, id: MembershipId) -> Vec<SessionId> {
    sqlx::query_scalar(
        "SELECT s.id FROM memberships m
           JOIN session_attendance a ON a.client_id = m.client_id AND a.presence = 'present'
           JOIN sessions s ON s.id = a.session_id AND s.org_id = m.org_id AND s.status = 'completed'
           JOIN membership_groups mg ON mg.membership_id = m.id AND mg.group_id = s.group_id
          WHERE m.id = $1 AND NOT EXISTS (SELECT 1 FROM membership_debits d
                WHERE d.session_id = s.id AND d.client_id = m.client_id AND d.reversed_at IS NULL)
          ORDER BY s.date, s.start_time, s.id",
    )
    .bind(id)
    .fetch_all(&f.db.pool)
    .await
    .unwrap()
}

/// Активный абонемент на ноябрь (01.11–30.11) с названием [name] и режимом закрытия [close_mode].
async fn november(
    f: &MembershipFixture,
    client: ClientId,
    close_mode: CloseMode,
    name: &str,
) -> MembershipId {
    let issue = issue_with(|it| {
        it.issued_on = nov(1);
        it.close_mode = close_mode;
        it.name = name.into();
    });
    f.issue(client, issue).await.unwrap().terms().id
}

mod storage {
    use super::*;

    #[tokio::test]
    async fn immediate_issue_is_active_from_issue_date_with_inclusive_end() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;

        let active = active(f.reload(id).await.unwrap());
        assert_eq!(active.start_date, oct(16));
        assert_eq!(active.end_date, nov(15));
        assert_eq!(active.terms.sessions_remaining, Some(8));
        assert_eq!(active.terms.issued_by, Some(f.ctx.employee.id));
        assert_eq!(active.terms.issued_on, oct(16));
        assert_eq!(f.event_kinds(id).await.unwrap(), ["ISSUED", "ACTIVATED"]);
    }

    #[tokio::test]
    async fn past_on_date_activates_with_that_date() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnDate(oct(10)));
        let issued = f.issue(f.client().await.unwrap(), issue).await.unwrap();

        assert_eq!(active(issued).start_date, oct(10));
    }

    #[tokio::test]
    async fn future_on_date_is_inactive_without_dates() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnDate(oct(20)));
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        let reloaded = f.reload(id).await.unwrap();
        assert!(matches!(reloaded, Membership::Inactive(_)));
        assert_eq!(reloaded.terms().activation, Activation::OnDate(oct(20)));
        assert_eq!(f.event_kinds(id).await.unwrap(), ["ISSUED"]);
    }

    #[tokio::test]
    async fn first_visit_keeps_deadline() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnFirstVisit(Some(oct(25))));
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        assert_eq!(
            f.reload(id).await.unwrap().terms().activation,
            Activation::OnFirstVisit(Some(oct(25)))
        );
    }

    #[tokio::test]
    async fn unlimited_is_stored_as_null_sessions() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.sessions = None);
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        let reloaded = f.reload(id).await.unwrap();
        assert_eq!(reloaded.terms().sessions_total, None);
        assert_eq!(reloaded.terms().sessions_remaining, None);
    }

    #[tokio::test]
    async fn system_context_of_usd_org_reads_price_in_usd() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;
        sqlx::query("UPDATE organizations SET currency = 'USD' WHERE id = $1")
            .bind(f.ctx.org_id)
            .execute(&f.db.pool)
            .await
            .unwrap();

        let mut tx = f.db.pool.begin().await.unwrap();
        let system = crate::org::system_ctx(&mut tx, f.ctx.org_id).await.unwrap();
        let price = by_id(Actor::System(&system), &mut tx, id)
            .await
            .unwrap()
            .terms()
            .price;
        assert_eq!(price, Money::new(400_000, Currency::Usd));
    }

    #[tokio::test]
    async fn inactive_is_activated() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnFirstVisit(None));
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        let actor = Actor::System(&f.system);
        let activated: Result<_, AppError> = attempt!(f, tx => {
            let Membership::Inactive(inactive) = by_id(actor, &mut tx, id).await? else {
                panic!("ожидался неактивированный абонемент");
            };
            inactive.activate(actor, &mut tx, oct(18), ActivationReason::FirstVisit).await
        });
        activated.unwrap();

        let active = active(f.reload(id).await.unwrap());
        assert_eq!(active.start_date, oct(18));
        assert_eq!(active.end_date, nov(17));
    }

    #[tokio::test]
    async fn active_is_closed() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;

        close(&f, id, TODAY).await.unwrap();

        let closed = closed(f.reload(id).await.unwrap());
        assert_eq!(closed.close_reason, CloseReason::Manual);
        assert_eq!(closed.closed_on, oct(16));
        assert_eq!(
            f.event_kinds(id).await.unwrap(),
            ["ISSUED", "ACTIVATED", "CLOSED"]
        );
    }

    #[tokio::test]
    async fn inactive_is_not_closed() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnFirstVisit(None));
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        assert_eq!(code(close(&f, id, TODAY).await), "MEMBERSHIP_NOT_ACTIVE");
        assert!(matches!(
            f.reload(id).await.unwrap(),
            Membership::Inactive(_)
        ));
    }

    #[tokio::test]
    async fn inactive_is_revoked() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnDate(oct(20)));
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;

        revoke(&f, id).await.unwrap();

        assert_eq!(revoked(f.reload(id).await.unwrap()).start_date, None);
        assert_eq!(f.event_kinds(id).await.unwrap(), ["ISSUED", "REVOKED"]);
    }

    #[tokio::test]
    async fn revoked_active_keeps_dates() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;

        revoke(&f, id).await.unwrap();

        assert_eq!(
            revoked(f.reload(id).await.unwrap()).start_date,
            Some(oct(16))
        );
    }

    #[tokio::test]
    async fn closed_and_revoked_are_final() {
        let f = MembershipFixture::new().await.unwrap();
        let closed_id = issued(&f, f.client().await.unwrap()).await;
        close(&f, closed_id, TODAY).await.unwrap();
        let revoked_id = issued(&f, f.client().await.unwrap()).await;
        revoke(&f, revoked_id).await.unwrap();

        assert_eq!(code(revoke(&f, closed_id).await), "MEMBERSHIP_FINAL");
        assert_eq!(code(close(&f, closed_id, TODAY).await), "MEMBERSHIP_FINAL");
        assert_eq!(code(close(&f, revoked_id, TODAY).await), "MEMBERSHIP_FINAL");
        closed(f.reload(closed_id).await.unwrap());
        revoked(f.reload(revoked_id).await.unwrap());
        assert_eq!(
            f.event_kinds(closed_id).await.unwrap(),
            ["ISSUED", "ACTIVATED", "CLOSED"]
        );
    }

    #[tokio::test]
    async fn invalid_issues_are_rejected_and_not_stored() {
        let f = MembershipFixture::new().await.unwrap();
        let (other, foreign_group) = f.other_org().await.unwrap();
        let foreign_tariff = TariffPlanId::generate();
        sqlx::query(
            "INSERT INTO subscription_tariffs (id, org_id, name, duration_value, duration_unit, price)
             VALUES ($1, $2, 'Чужой', 1, 'MONTHS', 1000)",
        )
        .bind(foreign_tariff)
        .bind(other.org_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let client = f.client().await.unwrap();

        let cases = [
            (
                "UNLIMITED_CLOSE_ON_LAST_SESSION",
                issue_with(|it| {
                    it.sessions = None;
                    it.close_mode = CloseMode::OnLastSession;
                }),
                None,
            ),
            (
                "MEMBERSHIP_GROUPS_REQUIRED",
                issue_with(|it| it.group_ids = Some(vec![])),
                None,
            ),
            (
                "GROUP_NOT_FOUND",
                issue_with(|it| it.group_ids = Some(vec![f.group_id, foreign_group])),
                None,
            ),
            ("TARIFF_NOT_FOUND", Issue::default(), Some(foreign_tariff)),
        ];
        for (expected, issue, tariff) in cases {
            let result = f
                .try_issue_with_tariff(client, issue, tariff)
                .await
                .unwrap();
            assert_eq!(code(result), expected);
            assert!(names_for(&f, client).await.is_empty(), "{expected}");
        }
    }

    #[tokio::test]
    async fn groups_are_stored_with_names() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;

        assert_eq!(
            f.reload(id).await.unwrap().terms().groups,
            [MembershipGroup {
                id: f.group_id,
                name: "Дети 7–9".into()
            }]
        );
    }

    #[tokio::test]
    async fn for_client_and_by_id_see_only_own_org() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        f.issue(client, issue_with(|it| it.name = "Свой".into()))
            .await
            .unwrap();
        let (other, group) = f.other_org().await.unwrap();
        let foreign_client = f.client_of(&other).await.unwrap();
        let issue = issue_with(|it| it.name = "Чужой".into());
        let foreign = f
            .try_issue_as(&other, group, foreign_client, issue, None)
            .await
            .unwrap()
            .unwrap()
            .terms()
            .id;

        assert_eq!(names_for(&f, client).await, ["Свой"]);
        assert!(names_for(&f, foreign_client).await.is_empty());
        let mut conn = f.db.pool.acquire().await.unwrap();
        assert_eq!(
            code(by_id(Actor::Employee(&f.ctx), &mut conn, foreign).await),
            "MEMBERSHIP_NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn freeze_by_employee_and_unfreeze_by_system_are_audited() {
        let f = MembershipFixture::new().await.unwrap();
        let id = issued(&f, f.client().await.unwrap()).await;
        freeze(&f, id, oct(20), oct(29), "болезнь", TODAY)
            .await
            .unwrap();
        let actor = Actor::System(&f.system);
        let unfrozen: Result<_, AppError> = attempt!(f, tx => {
            active(by_id(actor, &mut tx, id).await?).unfreeze(actor, &mut tx, oct(20), oct(20), UnfreezeReason::Expired).await
        });
        unfrozen.unwrap();

        let rows: Vec<(String, Value)> = audit_rows(&f, id)
            .await
            .into_iter()
            .filter(|(_, data)| data.get("freezeStart").is_some())
            .collect();
        assert_eq!(
            rows,
            [
                (
                    f.ctx.username.clone(),
                    json!({"action":"FROZEN","unfreezeReason":null,"freezeStart":"2026-10-20","freezeEnd":"2026-10-29","freezeReason":"болезнь","membershipEndDate":"2026-11-25"})
                ),
                (
                    "Система".to_owned(),
                    json!({"action":"UNFROZEN","unfreezeReason":"EXPIRED","freezeStart":"2026-10-20","freezeEnd":"2026-10-29","freezeReason":"болезнь","membershipEndDate":"2026-11-15"})
                ),
            ]
        );
    }
}

mod reconciliation {
    use super::*;

    #[tokio::test]
    async fn presence_debits_and_writes_history() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = issued(&f, client).await;

        let session = attended(&f, client, oct(16), "present", TODAY).await;

        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(7));
        assert_eq!(
            f.event_kinds(id).await.unwrap(),
            ["ISSUED", "ACTIVATED", "DEBITED"]
        );
    }

    #[tokio::test]
    async fn absence_and_open_journal_are_not_debited() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        issued(&f, client).await;
        let absent = attended(&f, client, oct(16), "absent", TODAY).await;
        let open = f
            .session_in(f.group_id, oct(16), "scheduled")
            .await
            .unwrap();
        f.mark(open, client, Some("present")).await.unwrap();
        f.reconcile(open, client, TODAY).await.unwrap().unwrap();

        assert_eq!(f.debited_from(absent, client).await.unwrap(), None);
        assert_eq!(f.debited_from(open, client).await.unwrap(), None);
    }

    #[tokio::test]
    async fn redelivery_does_not_debit_twice() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = issued(&f, client).await;
        let session = attended(&f, client, oct(16), "present", TODAY).await;

        f.reconcile(session, client, TODAY).await.unwrap().unwrap();

        assert_eq!(f.debit_rows(session, client).await.unwrap(), 1);
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(7));
    }

    #[tokio::test]
    async fn changed_mark_reverses_and_debits_again() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = issued(&f, client).await;
        let session = attended(&f, client, oct(16), "present", TODAY).await;

        f.mark(session, client, Some("absent")).await.unwrap();
        f.reconcile(session, client, TODAY).await.unwrap().unwrap();
        assert_eq!(f.debited_from(session, client).await.unwrap(), None);
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(8));

        f.mark(session, client, Some("present")).await.unwrap();
        f.reconcile(session, client, TODAY).await.unwrap().unwrap();
        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
        assert_eq!(
            f.event_kinds(id).await.unwrap(),
            [
                "ISSUED",
                "ACTIVATED",
                "DEBITED",
                "DEBIT_REVERSED",
                "DEBITED"
            ]
        );
    }

    #[tokio::test]
    async fn reversed_event_order_follows_current_state() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        issued(&f, client).await;
        let session = attended(&f, client, oct(16), "absent", TODAY).await;

        f.reconcile(session, client, TODAY).await.unwrap().unwrap();

        assert_eq!(f.debit_rows(session, client).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn last_debit_closes_reverse_returns_to_closed_and_new_presence_is_not_debited() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| {
            it.close_mode = CloseMode::OnLastSession;
            it.sessions = Some(1);
        });
        let id = f.issue(client, issue).await.unwrap().terms().id;
        let session = attended(&f, client, oct(16), "present", TODAY).await;
        assert_eq!(
            closed(f.reload(id).await.unwrap()).terms.sessions_remaining,
            Some(0)
        );

        f.mark(session, client, Some("absent")).await.unwrap();
        f.reconcile(session, client, TODAY).await.unwrap().unwrap();
        assert_eq!(
            closed(f.reload(id).await.unwrap()).terms.sessions_remaining,
            Some(1)
        );

        f.mark(session, client, Some("present")).await.unwrap();
        f.reconcile(session, client, TODAY).await.unwrap().unwrap();
        assert_eq!(f.debited_from(session, client).await.unwrap(), None);
        closed(f.reload(id).await.unwrap());
    }

    #[tokio::test]
    async fn first_visit_activates_backdated_and_reverse_keeps_activation() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| {
            it.activation = Activation::OnFirstVisit(None);
            it.issued_on = oct(8);
        });
        let id = f.issue(client, issue).await.unwrap().terms().id;
        let session = attended(&f, client, oct(10), "present", oct(12)).await;
        assert_eq!(active(f.reload(id).await.unwrap()).start_date, oct(10));

        f.mark(session, client, Some("absent")).await.unwrap();
        f.reconcile(session, client, oct(12))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(active(f.reload(id).await.unwrap()).start_date, oct(10));
    }

    #[tokio::test]
    async fn late_first_visit_counts_term_from_session_date() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| {
            it.activation = Activation::OnFirstVisit(None);
            it.issued_on = oct(8);
        });
        let id = f.issue(client, issue).await.unwrap().terms().id;

        let session = attended(&f, client, oct(10), "present", nov(20)).await;

        let active = active(f.reload(id).await.unwrap());
        assert_eq!(active.start_date, oct(10));
        assert_eq!(active.end_date, nov(9));
        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
    }

    #[tokio::test]
    async fn first_visit_is_the_first_reconciled_session() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| {
            it.activation = Activation::OnFirstVisit(None);
            it.issued_on = oct(1);
        });
        let id = f.issue(client, issue).await.unwrap().terms().id;
        let earlier = f.session(oct(10)).await.unwrap();
        let later = f.session(oct(12)).await.unwrap();
        f.mark(earlier, client, Some("present")).await.unwrap();
        f.mark(later, client, Some("present")).await.unwrap();

        f.reconcile(later, client, TODAY).await.unwrap().unwrap();
        f.reconcile(earlier, client, TODAY).await.unwrap().unwrap();

        assert_eq!(active(f.reload(id).await.unwrap()).start_date, oct(12));
        assert_eq!(f.debited_from(earlier, client).await.unwrap(), None);
    }

    #[tokio::test]
    async fn session_before_background_on_date_activation() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| it.activation = Activation::OnDate(oct(20)));
        let id = f.issue(client, issue).await.unwrap().terms().id;

        let session = attended(&f, client, oct(20), "present", oct(20)).await;

        assert_eq!(active(f.reload(id).await.unwrap()).start_date, oct(20));
        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
    }

    #[tokio::test]
    async fn other_group_session_is_not_debited() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        issued(&f, client).await;
        let other = f.group("Взрослые").await.unwrap();
        let session = f.session_in(other, oct(16), "completed").await.unwrap();
        f.mark(session, client, Some("present")).await.unwrap();

        f.reconcile(session, client, TODAY).await.unwrap().unwrap();

        assert_eq!(f.debited_from(session, client).await.unwrap(), None);
    }

    #[tokio::test]
    async fn concurrent_debits_of_the_last_session() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = f
            .issue(client, issue_with(|it| it.sessions = Some(1)))
            .await
            .unwrap()
            .terms()
            .id;
        let first = f.session(oct(16)).await.unwrap();
        let second = f.session(oct(17)).await.unwrap();
        f.mark(first, client, Some("present")).await.unwrap();
        f.mark(second, client, Some("present")).await.unwrap();

        let (a, b) = tokio::join!(
            f.reconcile(first, client, TODAY),
            f.reconcile(second, client, TODAY)
        );
        a.unwrap().ok();
        b.unwrap().ok();

        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(0));
        let mut debited = Vec::new();
        for session in [first, second] {
            debited.extend(f.debited_from(session, client).await.unwrap());
        }
        assert_eq!(debited, [id]);
    }

    #[tokio::test]
    async fn stale_remaining_is_a_conflict_not_a_debt() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = f
            .issue(client, issue_with(|it| it.sessions = Some(1)))
            .await
            .unwrap()
            .terms()
            .id;
        let session = f.session(oct(16)).await.unwrap();
        let stale = active(f.reload(id).await.unwrap());
        f.set_remaining(id, 0).await.unwrap();
        f.mark(session, client, Some("present")).await.unwrap();

        let actor = Actor::System(&f.system);
        let result: Result<_, AppError> = attempt!(f, tx => {
            let participation = lock_participation(f.ctx.org_id, &mut tx, session, client).await?.unwrap();
            stale.debit(actor, &mut tx, &participation, oct(16)).await
        });

        assert!(matches!(result, Err(AppError::Internal(_))), "{result:?}");
        assert_eq!(f.debit_rows(session, client).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn membership_with_debits_is_not_revoked() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = issued(&f, client).await;
        attended(&f, client, oct(16), "present", TODAY).await;

        assert_eq!(code(revoke(&f, id).await), "MEMBERSHIP_HAS_DEBITS");
        active(f.reload(id).await.unwrap());
    }

    #[tokio::test]
    async fn inactive_stays_when_active_exists() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let active_id = issued(&f, client).await;
        let first_visit = f
            .issue(
                client,
                issue_with(|it| it.activation = Activation::OnFirstVisit(None)),
            )
            .await
            .unwrap()
            .terms()
            .id;

        let session = attended(&f, client, oct(16), "present", TODAY).await;

        assert_eq!(
            f.debited_from(session, client).await.unwrap(),
            Some(active_id)
        );
        assert!(matches!(
            f.reload(first_visit).await.unwrap(),
            Membership::Inactive(_)
        ));
    }

    #[tokio::test]
    async fn foreign_org_participation_is_ignored() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        issued(&f, client).await;
        let session = f.session(oct(16)).await.unwrap();
        f.mark(session, client, Some("present")).await.unwrap();
        let foreign = athletica_core::auth::SystemCtx {
            org_id: athletica_core::ids::OrgId::generate(),
            currency: f.system.currency,
        };

        let mut tx = f.db.pool.begin().await.unwrap();
        let applied = reconcile_debit(
            Actor::System(&foreign),
            &mut tx,
            session,
            client,
            TODAY,
            MembershipFixture::noon(TODAY).unwrap(),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        assert!(applied.is_none());
        assert_eq!(f.debit_rows(session, client).await.unwrap(), 0);
    }
}

mod debt {
    use super::*;

    #[tokio::test]
    async fn visit_without_membership_is_unpaid_cancelled_and_absence_are_not() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let unpaid = attended(&f, client, oct(10), "present", TODAY).await;
        attended(&f, client, oct(11), "absent", TODAY).await;
        let cancelled = f
            .session_in(f.group_id, oct(12), "cancelled")
            .await
            .unwrap();
        f.mark(cancelled, client, Some("present")).await.unwrap();
        let id = issued(&f, client).await;

        assert_eq!(unpaid_of(&f, id).await, [unpaid]);
    }

    #[tokio::test]
    async fn repaying_session_before_term_keeps_start_date() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let session = attended(&f, client, oct(10), "present", TODAY).await;
        let issue = issue_with(|it| it.activation = Activation::OnDate(oct(11)));
        let id = f.issue(client, issue).await.unwrap().terms().id;

        repay(&f, id, &[session], TODAY).await.unwrap();

        let active = active(f.reload(id).await.unwrap());
        assert_eq!(active.start_date, oct(11));
        assert_eq!(active.terms.sessions_remaining, Some(7));
        assert!(unpaid_of(&f, id).await.is_empty());
        assert_eq!(
            f.event_kinds(id).await.unwrap().last().map(String::as_str),
            Some("DEBITED")
        );
    }

    #[tokio::test]
    async fn partial_repayment() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let mut sessions = Vec::new();
        for day in [10, 11, 12] {
            sessions.push(attended(&f, client, oct(day), "present", TODAY).await);
        }
        let id = issued(&f, client).await;

        repay(&f, id, &sessions[..2], TODAY).await.unwrap();

        assert_eq!(unpaid_of(&f, id).await, [sessions[2]]);
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(6));
    }

    #[tokio::test]
    async fn more_than_remaining_is_rejected_and_nothing_debited() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let sessions = [
            attended(&f, client, oct(10), "present", TODAY).await,
            attended(&f, client, oct(11), "present", TODAY).await,
        ];
        let id = f
            .issue(client, issue_with(|it| it.sessions = Some(1)))
            .await
            .unwrap()
            .terms()
            .id;

        assert_eq!(
            code(repay(&f, id, &sessions, TODAY).await),
            "DEBT_EXCEEDS_REMAINING"
        );
        assert_eq!(unpaid_of(&f, id).await.len(), 2);
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(1));
    }

    #[tokio::test]
    async fn repayment_from_inactive_is_rejected() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let session = attended(&f, client, oct(10), "present", TODAY).await;
        let id = issued(&f, client).await;
        close(&f, id, TODAY).await.unwrap();

        assert_eq!(
            code(repay(&f, id, &[session], TODAY).await),
            "MEMBERSHIP_NOT_ACTIVE"
        );
    }

    #[tokio::test]
    async fn session_already_debited_by_other_membership() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let session = attended(&f, client, oct(10), "present", TODAY).await;
        let first = f
            .issue(client, issue_with(|it| it.name = "Первый".into()))
            .await
            .unwrap()
            .terms()
            .id;
        let second = f
            .issue(client, issue_with(|it| it.name = "Второй".into()))
            .await
            .unwrap()
            .terms()
            .id;
        repay(&f, first, &[session], TODAY).await.unwrap();

        assert_eq!(
            code(repay(&f, second, &[session], TODAY).await),
            "ALREADY_DEBITED"
        );
        assert_eq!(remaining(&f.reload(second).await.unwrap()), Some(8));
    }

    #[tokio::test]
    async fn empty_set_and_foreign_group_change_nothing_and_duplicates_debit_once() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let valid = attended(&f, client, oct(10), "present", TODAY).await;
        let other = f.group("Другая группа").await.unwrap();
        let invalid = f.session_in(other, oct(11), "completed").await.unwrap();
        f.mark(invalid, client, Some("present")).await.unwrap();
        let id = f
            .issue(client, issue_with(|it| it.sessions = Some(1)))
            .await
            .unwrap()
            .terms()
            .id;
        let history = f.event_kinds(id).await.unwrap();

        for (expected, ids) in [
            ("DEBT_SESSIONS_REQUIRED", vec![]),
            ("SESSION_NOT_UNPAID", vec![valid, invalid]),
        ] {
            assert_eq!(code(repay(&f, id, &ids, TODAY).await), expected);
            assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(1));
            assert_eq!(f.event_kinds(id).await.unwrap(), history);
            assert_eq!(f.debit_rows(valid, client).await.unwrap(), 0);
        }

        repay(&f, id, &[valid, valid], TODAY).await.unwrap();
        assert_eq!(remaining(&f.reload(id).await.unwrap()), Some(0));
        assert_eq!(f.debit_rows(valid, client).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn automatic_debit_and_repayment_lock_participation_before_membership() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let issue = issue_with(|it| {
            it.sessions = Some(1);
            it.close_mode = CloseMode::OnLastSession;
        });
        let id = f.issue(client, issue).await.unwrap().terms().id;
        let session = f.session(oct(16)).await.unwrap();
        f.mark(session, client, Some("present")).await.unwrap();

        let mut automatic = f.db.pool.begin().await.unwrap();
        let applied = reconcile_debit(
            Actor::System(&f.system),
            &mut automatic,
            session,
            client,
            TODAY,
            MembershipFixture::noon(TODAY).unwrap(),
        )
        .await
        .unwrap();
        let sessions = [session];
        let repayment = repay(&f, id, &sessions, TODAY);
        let commit = async {
            tokio::task::yield_now().await;
            automatic.commit().await.unwrap();
        };
        let (repaid, ()) = tokio::join!(repayment, commit);

        assert_eq!(applied.map(|it| it.membership.terms().id), Some(id));
        assert_eq!(code(repaid), "ALREADY_DEBITED");
        assert_eq!(f.debit_rows(session, client).await.unwrap(), 1);
    }
}

mod extension {
    use super::*;

    #[tokio::test]
    async fn extension_changes_only_end_and_is_recorded() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        let before = active(f.reload(id).await.unwrap());

        extend(&f, id, dec(15), "  перенос сборов  ", nov(1))
            .await
            .unwrap();

        let extended = active(f.reload(id).await.unwrap());
        assert_eq!(extended.end_date, dec(15));
        assert_eq!(extended.start_date, before.start_date);
        assert_eq!(
            extended.terms.sessions_remaining,
            before.terms.sessions_remaining
        );
        assert_eq!(
            f.event_kinds(id).await.unwrap().last().map(String::as_str),
            Some("EXTENDED")
        );
        let (author, data) = audit_rows(&f, id).await.pop().unwrap();
        assert_eq!(author, f.ctx.username);
        let data = data.to_string();
        assert!(data.contains("\"EXTENDED\""), "{data}");
        assert!(
            data.contains("2026-11-30") && data.contains("2026-12-15"),
            "{data}"
        );
        assert!(data.contains("\"перенос сборов\""), "{data}");
    }

    #[tokio::test]
    async fn invalid_extensions_change_nothing() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        let events = f.event_kinds(id).await.unwrap();
        let audit = audit_rows(&f, id).await;

        for (expected, end, reason) in [
            ("EXTENSION_NOT_LATER", nov(30), "перенос сборов"),
            ("EXTENSION_NOT_LATER", nov(20), "перенос сборов"),
            ("EXTENSION_REASON_REQUIRED", dec(15), ""),
            ("EXTENSION_REASON_REQUIRED", dec(15), "   "),
        ] {
            assert_eq!(code(extend(&f, id, end, reason, nov(1)).await), expected);
        }

        assert_eq!(active(f.reload(id).await.unwrap()).end_date, nov(30));
        assert_eq!(f.event_kinds(id).await.unwrap(), events);
        assert_eq!(audit_rows(&f, id).await, audit);
    }

    #[tokio::test]
    async fn frozen_is_not_extended() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(10), nov(12), "отпуск", nov(1))
            .await
            .unwrap();
        let frozen_end = active(f.reload(id).await.unwrap()).end_date;

        assert_eq!(
            code(extend(&f, id, dec(31), "перенос сборов", nov(1)).await),
            "MEMBERSHIP_FROZEN"
        );
        assert_eq!(active(f.reload(id).await.unwrap()).end_date, frozen_end);
        assert_eq!(
            f.event_kinds(id).await.unwrap().last().map(String::as_str),
            Some("FROZEN")
        );
    }

    #[tokio::test]
    async fn expired_freeze_is_cleared_before_extension() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(3), "отпуск", nov(1))
            .await
            .unwrap();

        extend(&f, id, dec(31), "перенос сборов", nov(4))
            .await
            .unwrap();

        let extended = active(f.reload(id).await.unwrap());
        assert_eq!(extended.freeze, None);
        assert_eq!(extended.end_date, dec(31));
        let events = f.event_kinds(id).await.unwrap();
        assert_eq!(events[events.len() - 2..], ["UNFROZEN", "EXTENDED"]);
    }

    #[tokio::test]
    async fn inactive_closed_and_revoked_are_not_extended() {
        let f = MembershipFixture::new().await.unwrap();
        let issue = issue_with(|it| {
            it.activation = Activation::OnFirstVisit(None);
            it.issued_on = nov(1);
        });
        let inactive = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;
        let closed = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        close(&f, closed, nov(1)).await.unwrap();
        let revoked = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        revoke(&f, revoked).await.unwrap();

        for (id, expected) in [
            (inactive, "MEMBERSHIP_NOT_ACTIVE"),
            (closed, "MEMBERSHIP_FINAL"),
            (revoked, "MEMBERSHIP_FINAL"),
        ] {
            assert_eq!(
                code(extend(&f, id, dec(31), "перенос", nov(1)).await),
                expected
            );
            assert!(
                !f.event_kinds(id)
                    .await
                    .unwrap()
                    .contains(&"EXTENDED".to_owned())
            );
        }
    }

    /// Отмечает уведомление «к закрытию» абонемента [id] как отправленное.
    async fn mark_close_notified(f: &MembershipFixture, id: MembershipId) {
        sqlx::query(
            "UPDATE memberships SET close_notified_at = TIMESTAMPTZ '2026-12-01T09:00:00Z' WHERE id = $1",
        )
        .bind(id)
        .execute(&f.db.pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn extending_expired_membership_ends_notification_episode() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        mark_close_notified(&f, id).await;

        extend(&f, id, dec(31), "перенос сборов", dec(5))
            .await
            .unwrap();

        let extended = active(f.reload(id).await.unwrap());
        assert_eq!(extended.close_notified_at, None);
        assert!(!extended.status_at(dec(5)).close_pending);
    }

    #[tokio::test]
    async fn extending_membership_without_sessions_keeps_notification() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        f.set_remaining(id, 0).await.unwrap();
        mark_close_notified(&f, id).await;

        extend(&f, id, dec(31), "перенос сборов", dec(5))
            .await
            .unwrap();

        assert!(
            active(f.reload(id).await.unwrap())
                .close_notified_at
                .is_some()
        );
    }
}

mod freezing {
    use super::*;

    /// Последняя запись аудита абонемента [id]: автор и данные текстом.
    async fn last_audit(f: &MembershipFixture, id: MembershipId) -> (String, String) {
        let (author, data) = audit_rows(f, id).await.pop().unwrap();
        (author, data.to_string())
    }

    #[tokio::test]
    async fn freeze_shifts_term_and_is_recorded() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;

        freeze(&f, id, nov(1), nov(14), "отпуск", nov(1))
            .await
            .unwrap();

        let frozen = active(f.reload(id).await.unwrap());
        assert_eq!(frozen.end_date, dec(14));
        assert_eq!(
            frozen.freeze,
            Some(MembershipFreeze {
                start: nov(1),
                end: nov(14),
                reason: "отпуск".into(),
                frozen_by: Some(f.ctx.employee.id),
            })
        );
        assert_eq!(
            f.event_kinds(id).await.unwrap().last().map(String::as_str),
            Some("FROZEN")
        );
        let (author, data) = last_audit(&f, id).await;
        assert_eq!(author, f.ctx.username);
        assert!(data.contains("отпуск"));
    }

    #[tokio::test]
    async fn invalid_freezes_change_nothing() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        let today = nov(5);

        for (expected, start, end, reason) in [
            ("FREEZE_PERIOD_INVALID", nov(10), nov(9), "отпуск"),
            ("FREEZE_IN_PAST", nov(4), nov(9), "отпуск"),
            ("FREEZE_AFTER_END", dec(1), dec(9), "отпуск"),
            ("FREEZE_REASON_REQUIRED", nov(10), nov(12), " "),
        ] {
            assert_eq!(
                code(freeze(&f, id, start, end, reason, today).await),
                expected
            );
        }
        freeze(&f, id, nov(10), nov(12), "отпуск", today)
            .await
            .unwrap();
        assert_eq!(
            code(freeze(&f, id, nov(20), nov(22), "отпуск", today).await),
            "MEMBERSHIP_ALREADY_FROZEN"
        );
        let issue = issue_with(|it| {
            it.activation = Activation::OnFirstVisit(None);
            it.issued_on = nov(1);
        });
        let inactive = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;
        assert_eq!(
            code(freeze(&f, inactive, nov(10), nov(12), "отпуск", today).await),
            "MEMBERSHIP_NOT_ACTIVE"
        );

        assert_eq!(active(f.reload(id).await.unwrap()).end_date, dec(3));
        let frozen = audit_rows(&f, id)
            .await
            .iter()
            .filter(|(_, data)| data.to_string().contains("\"FROZEN\""))
            .count();
        assert_eq!(frozen, 1);
    }

    #[tokio::test]
    async fn manual_unfreeze_returns_unused_days() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();

        unfreeze(&f, id, nov(15)).await.unwrap();

        let unfrozen = active(f.reload(id).await.unwrap());
        assert_eq!(unfrozen.freeze, None);
        assert_eq!(unfrozen.end_date, dec(14));
        let events = f.event_kinds(id).await.unwrap();
        assert_eq!(events[events.len() - 2..], ["FROZEN", "UNFROZEN"]);
        assert!(last_audit(&f, id).await.1.contains("MANUAL"));
    }

    #[tokio::test]
    async fn manual_unfreeze_on_start_day_keeps_term() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();

        unfreeze(&f, id, nov(1)).await.unwrap();

        assert_eq!(active(f.reload(id).await.unwrap()).end_date, nov(30));
    }

    #[tokio::test]
    async fn cancelling_scheduled_freeze_restores_term() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(10), nov(20), "отпуск", nov(1))
            .await
            .unwrap();

        unfreeze(&f, id, nov(1)).await.unwrap();

        assert_eq!(active(f.reload(id).await.unwrap()).end_date, nov(30));
        assert!(last_audit(&f, id).await.1.contains("CANCELLED"));
    }

    #[tokio::test]
    async fn unfreeze_without_freeze_fails() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;

        assert_eq!(
            code(unfreeze(&f, id, nov(1)).await),
            "MEMBERSHIP_NOT_FROZEN"
        );
    }

    #[tokio::test]
    async fn freeze_again_after_clearing() {
        let f = MembershipFixture::new().await.unwrap();
        let id = november(&f, f.client().await.unwrap(), CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(3), "отпуск", nov(1))
            .await
            .unwrap();

        freeze(&f, id, nov(10), nov(12), "отпуск", nov(10))
            .await
            .unwrap();

        let active = active(f.reload(id).await.unwrap());
        assert_eq!(
            active.freeze,
            Some(MembershipFreeze {
                start: nov(10),
                end: nov(12),
                reason: "отпуск".into(),
                frozen_by: Some(f.ctx.employee.id),
            })
        );
        assert_eq!(active.end_date, dec(6));
        let events = f.event_kinds(id).await.unwrap();
        assert_eq!(events[events.len() - 3..], ["FROZEN", "UNFROZEN", "FROZEN"]);
    }

    #[tokio::test]
    async fn visit_during_freeze_clears_it_and_is_debited() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = november(&f, client, CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();

        let session = attended(&f, client, nov(15), "present", nov(15)).await;
        f.reconcile(session, client, nov(15))
            .await
            .unwrap()
            .unwrap();

        let after = active(f.reload(id).await.unwrap());
        assert_eq!(after.freeze, None);
        assert_eq!(after.end_date, dec(14));
        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
        assert_eq!(after.terms.sessions_remaining, Some(7));
        assert!(last_audit(&f, id).await.1.contains("VISIT"));
    }

    #[tokio::test]
    async fn visit_on_freeze_start_clears_it_without_shift() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = november(&f, client, CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();

        attended(&f, client, nov(1), "present", nov(1)).await;

        let after = active(f.reload(id).await.unwrap());
        assert_eq!(after.end_date, nov(30));
        assert_eq!(after.freeze, None);
    }

    #[tokio::test]
    async fn visit_before_freeze_keeps_it() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = november(&f, client, CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(10), nov(20), "отпуск", nov(1))
            .await
            .unwrap();

        let session = attended(&f, client, nov(8), "present", nov(8)).await;

        let after = active(f.reload(id).await.unwrap());
        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(id));
        assert_eq!(after.freeze.map(|it| it.start), Some(nov(10)));
        assert_eq!(after.end_date, dec(11));
    }

    #[tokio::test]
    async fn reverse_after_visit_unfreeze_does_not_restore_freeze_and_absence_keeps_it() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let id = november(&f, client, CloseMode::Manual, "Ноябрь").await;
        freeze(&f, id, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();
        attended(&f, client, nov(14), "absent", nov(15)).await;
        assert_eq!(
            active(f.reload(id).await.unwrap())
                .freeze
                .map(|it| it.start),
            Some(nov(1))
        );

        let session = attended(&f, client, nov(15), "present", nov(15)).await;
        f.mark(session, client, Some("absent")).await.unwrap();
        f.reconcile(session, client, nov(15))
            .await
            .unwrap()
            .unwrap();

        let after = active(f.reload(id).await.unwrap());
        assert_eq!(after.freeze, None);
        assert_eq!(after.end_date, dec(14));
        assert_eq!(after.terms.sessions_remaining, Some(8));
    }

    #[tokio::test]
    async fn unfrozen_membership_is_picked_before_frozen() {
        let f = MembershipFixture::new().await.unwrap();
        let client = f.client().await.unwrap();
        let frozen = november(&f, client, CloseMode::Manual, "Замороженный").await;
        let other = november(&f, client, CloseMode::Manual, "Обычный").await;
        f.set_term(other, nov(1), dec(31)).await.unwrap();
        freeze(&f, frozen, nov(1), nov(21), "отпуск", nov(1))
            .await
            .unwrap();

        let session = attended(&f, client, nov(15), "present", nov(15)).await;

        assert_eq!(f.debited_from(session, client).await.unwrap(), Some(other));
        assert_eq!(
            active(f.reload(frozen).await.unwrap())
                .freeze
                .map(|it| it.start),
            Some(nov(1))
        );
    }
}
