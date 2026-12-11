//! Абонементы в фоне — аналог `DebitReconciliation`, `MembershipScheduler`, `ClosePendingNotice.kt` и
//! `CheckClientTask.kt`.
//!
//! Сверка списаний — обработчик событий посещаемости: решение принимается по текущему состоянию журнала, а не по
//! событию, поэтому повторная доставка и порядок событий одного участия не меняют итога. Ошибка (в том числе
//! перехваченный параллельной транзакцией абонемент) откатывает транзакцию, и шина повторяет событие.
//!
//! Планировщик раз в [`INTERVAL`] выбирает абонементы, которым по местной дате организации что-то положено, и
//! обрабатывает каждый в своей транзакции от имени системы, перепроверяя правило по свежему состоянию: повторный
//! проход ничего не меняет.

use std::sync::Arc;
use std::time::Duration;

use athletica_core::auth::Actor;
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, MembershipId, OrgId, SessionId, TaskId};
use athletica_core::values::NonBlankName;
use domain::events::DomainEvent;
use domain::memberships::{self, ActiveMembership, Membership};
use domain::notifications::{self, NotificationContent};
use domain::tasks::{self, TaskFields};
use domain::{employees, org};
use i18n::tasks::{CHECK_CLIENT_TASK_TITLE, check_client_task_description};
use jiff::Timestamp;
use jiff::civil::Date;
use sqlx::{PgConnection, PgPool};

use super::Job;
use super::events::EventBus;

/// Имя задачи планировщика — оно же в `jobs/run`.
pub const JOB: &str = "memberships";

/// Пауза между проходами планировщика.
const INTERVAL: Duration = Duration::from_secs(15 * 60);

/// Подписывает сверку списаний на события посещаемости `SessionCompleted`, `AttendanceChanged` и
/// `AttendanceMarked` шины [events]; «сегодня» и «сейчас» — из [clock].
pub fn subscribe(events: &mut EventBus, db: &PgPool, clock: &Arc<dyn Clock>) {
    for event_type in ["SessionCompleted", "AttendanceChanged", "AttendanceMarked"] {
        let (db, clock) = (db.clone(), clock.clone());
        events.on(event_type, move |org_id, event| {
            let (db, clock) = (db.clone(), clock.clone());
            Box::pin(async move {
                for (session_id, client_id) in participations(event) {
                    reconcile(&db, clock.as_ref(), org_id, session_id, client_id).await?;
                }
                Ok(())
            })
        });
    }
}

/// Участия, списание которых сверяется по событию [event]: весь итоговый состав проведённого занятия или одно
/// участие с изменённой отметкой.
fn participations(event: DomainEvent) -> Vec<(SessionId, ClientId)> {
    match event {
        DomainEvent::SessionCompleted {
            session_id,
            participants,
            ..
        } => participants
            .into_iter()
            .map(|it| (session_id, it.client_id))
            .collect(),
        DomainEvent::AttendanceChanged {
            session_id,
            client_id,
            ..
        }
        | DomainEvent::AttendanceMarked {
            session_id,
            client_id,
            ..
        } => vec![(session_id, client_id)],
        DomainEvent::SessionCancelled { .. } | DomainEvent::MembershipExpired { .. } => Vec::new(),
    }
}

/// Сверяет списание за участие клиента [client_id] в занятии [session_id] организации [org_id] с журналом в
/// отдельной транзакции от имени системы (`DebitReconciliation.reconcile`): уведомляет выдавшего при исчерпании
/// ручного абонемента в пределах срока, а после активации списанием создаёт задачу «Проверить клиента» при долгах.
pub async fn reconcile(
    db: &PgPool,
    clock: &dyn Clock,
    org_id: OrgId,
    session_id: SessionId,
    client_id: ClientId,
) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let system = org::system_ctx(&mut tx, org_id).await?;
    let actor = Actor::System(&system);
    let now = clock.now();
    let today = org::today_of(actor, &mut tx, now).await?;
    let debit =
        memberships::reconcile_debit(actor, &mut tx, session_id, client_id, today, now).await?;
    if let Some(debit) = debit {
        if let Membership::Active(active) = &debit.membership {
            notify_close_pending_if_due(actor, &mut tx, active.clone(), today, now).await?;
        }
        if debit.activated {
            create_check_client_task_if_debts(actor, &mut tx, &debit.membership, now).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Периодическая задача [`JOB`] над базой [db] с часами [clock].
pub fn job(db: &PgPool, clock: &Arc<dyn Clock>) -> Job {
    let (db, clock) = (db.clone(), clock.clone());
    Job {
        name: JOB,
        interval: INTERVAL,
        run: Box::new(move || {
            let (db, clock) = (db.clone(), clock.clone());
            Box::pin(async move { process_due(&db, clock.as_ref()).await })
        }),
    }
}

/// Один проход (`MembershipScheduler.processDue`): обрабатывает все абонементы, которым на сейчас положено
/// действие; ошибка одного абонемента пишется в лог и не останавливает остальные.
pub async fn process_due(db: &PgPool, clock: &dyn Clock) -> Result<(), AppError> {
    let due = read::memberships::due_memberships(&mut *db.acquire().await?, clock.now()).await?;
    for (org_id, id) in due {
        if let Err(err) = process(db, clock, org_id, id).await {
            tracing::error!("Ошибка обработки абонемента {id}: {err:#}");
        }
    }
    Ok(())
}

/// Применяет к абонементу [id] организации [org_id] положенное на сегодня действие по его текущему состоянию
/// (`MembershipScheduler.process`): календарный переход, после активации — задачу «Проверить клиента» при
/// долгах, у активного — публикацию истечения или уведомление об исчерпании.
async fn process(
    db: &PgPool,
    clock: &dyn Clock,
    org_id: OrgId,
    id: MembershipId,
) -> Result<(), AppError> {
    let mut tx = db.begin().await?;
    let system = org::system_ctx(&mut tx, org_id).await?;
    let actor = Actor::System(&system);
    let now = clock.now();
    let today = org::today_of(actor, &mut tx, now).await?;
    let previous = memberships::by_id(actor, &mut tx, id).await?;
    let was_inactive = matches!(previous, Membership::Inactive(_));
    let was_active = matches!(previous, Membership::Active(_));
    let updated = previous.advance_calendar(actor, &mut tx, today).await?;
    if let Membership::Active(active) = &updated {
        active
            .report_expiration_if_due(actor, &mut tx, today, now)
            .await?;
        if was_inactive {
            create_check_client_task_if_debts(actor, &mut tx, &updated, now).await?;
        } else if was_active {
            notify_close_pending_if_due(actor, &mut tx, active.clone(), today, now).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Отправляет выдавшему уведомление «к закрытию» по абонементу [membership], если на дату [today] оно положено,
/// и отмечает отправку моментом [now] — один раз на эпизод (`notifyClosePendingIfDue`). Выдавший неизвестен или
/// не может работать — уведомления и отметки нет. Возвращает абонемент после возможной отметки.
pub async fn notify_close_pending_if_due(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    membership: ActiveMembership,
    today: Date,
    now: Timestamp,
) -> Result<ActiveMembership, AppError> {
    let Some(issued_by) = membership.terms.issued_by else {
        return Ok(membership);
    };
    if !membership.close_notification_due_at(today)
        || !employees::is_active(actor, tx, issued_by).await?
    {
        return Ok(membership);
    }
    let content = NotificationContent::MembershipClosePending {
        client_id: membership.terms.client_id,
        membership_id: membership.terms.id,
        membership_name: membership.terms.name.clone(),
    };
    notifications::send(actor, tx, &content, &[issued_by], now).await?;
    membership.mark_close_notified(actor, tx, now).await
}

/// После активации абонемента [membership] без участия сотрудника создаёт задачу «Проверить клиента», если у
/// клиента есть неоплаченные занятия в группах абонемента (`createCheckClientTaskIfDebts`): с привязкой к
/// клиенту, без исполнителя, с названием абонемента и числом долгов. При активации списанием вызывается после
/// списания, поэтому активировавшее занятие в счёт не попадает.
pub async fn create_check_client_task_if_debts(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    membership: &Membership,
    now: Timestamp,
) -> Result<(), AppError> {
    let terms = membership.terms();
    let count = read::memberships::unpaid_sessions(actor, tx, terms.id)
        .await?
        .sessions
        .len();
    if count == 0 {
        return Ok(());
    }
    let fields = TaskFields {
        title: NonBlankName::try_from(CHECK_CLIENT_TASK_TITLE.get(actor.lang()).to_owned())?,
        description: check_client_task_description(actor.lang(), &terms.name, count),
        client_id: Some(terms.client_id),
        due_date: None,
        due_date_end: None,
    };
    tasks::create(actor, tx, TaskId::generate(), fields, now).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::{ActivationReason, CloseMode, CloseReason};
    use athletica_core::ids::EmployeeId;
    use domain::business_processes::{publication, templates};
    use domain::memberships::Activation;
    use domain::testing::{Issue, MembershipFixture};
    use jiff::civil::date;
    use jiff_sqlx::ToSqlx;
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::*;
    use crate::workers::Workers;
    use crate::workers::testing::{SettableClock, StubMailbox};

    mod expiration_episode;

    /// Окружение: фикстура абонементов и часы стенда.
    struct Env {
        /// Организация, сотрудник, группа и абонементы.
        f: MembershipFixture,
        /// Часы обработчиков и планировщика.
        clock: Arc<SettableClock>,
    }

    impl Env {
        /// Фикстура абонементов с часами на полдень 16.10.2026.
        async fn new() -> Self {
            let f = MembershipFixture::new().await.unwrap();
            let clock = SettableClock::new(MembershipFixture::noon(oct(16)).unwrap());
            Self { f, clock }
        }

        /// Часы на полдень [day] в UTC.
        fn at(&self, day: Date) {
            self.clock.set(MembershipFixture::noon(day).unwrap());
        }

        /// Один проход планировщика через `jobs/run`.
        async fn pass(&self) {
            self.workers().run_job_once(JOB).await.unwrap();
        }

        /// Воркеры над базой фикстуры с её часами.
        fn workers(&self) -> Workers {
            let clock: Arc<dyn Clock> = self.clock.clone();
            Workers::new(
                self.f.db.pool.clone(),
                clock,
                Arc::new(StubMailbox::default()),
            )
        }

        /// Выдаёт абонемент клиенту [client], изменив условия по умолчанию [change].
        async fn issue(&self, client: ClientId, change: impl FnOnce(&mut Issue)) -> MembershipId {
            let mut issue = Issue::default();
            change(&mut issue);
            self.f.issue(client, issue).await.unwrap().terms().id
        }

        /// Уведомления выдавшего сотрудника.
        async fn notifications(&self) -> i64 {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM notification_recipients WHERE employee_id = $1",
            )
            .bind(self.f.ctx.employee.id)
            .fetch_one(&self.f.db.pool)
            .await
            .unwrap()
        }

        /// Включает процесс истечения в организации фикстуры.
        async fn enable_expiration_process(&self) {
            let ctx = &self.f.ctx;
            let mut tx = self.f.db.pool.begin().await.unwrap();
            let draft = templates::install_template(
                ctx.into(),
                &mut tx,
                templates::Template::CloseExpired,
                ctx.lang,
            )
            .await
            .unwrap();
            publication::publish(ctx, &mut tx, draft.id, draft.revision, 0, self.clock.now())
                .await
                .unwrap();
            tx.commit().await.unwrap();
        }

        /// Сохранённая отметка истечения, число событий и готовых запусков абонемента [id].
        async fn expiration(&self, id: MembershipId) -> (Option<jiff_sqlx::Timestamp>, i64, i64) {
            sqlx::query_as(
                "SELECT m.expiration_reported_at, COUNT(e.id),
                        COUNT(r.id) FILTER (WHERE r.state = 'READY')
                 FROM memberships m
                 LEFT JOIN domain_events e ON e.org_id = m.org_id
                     AND e.event_type = 'MembershipExpired' AND e.payload->>'membershipId' = m.id::text
                 LEFT JOIN business_process_runs r ON (r.org_id, r.source_event_id) = (e.org_id, e.id)
                 WHERE m.id = $1 AND m.org_id = $2
                 GROUP BY m.id",
            )
            .bind(id)
            .bind(self.f.ctx.org_id)
            .fetch_one(&self.f.db.pool)
            .await
            .unwrap()
        }

        /// Описания задач клиента [client].
        async fn tasks_of(&self, client: ClientId) -> Vec<String> {
            sqlx::query_scalar("SELECT description FROM tasks WHERE client_id = $1")
                .bind(client)
                .fetch_all(&self.f.db.pool)
                .await
                .unwrap()
        }

        /// Проведённое занятие от [day] с отметкой «пришёл» клиента [client] без сверки.
        async fn attended(&self, client: ClientId, day: Date) -> SessionId {
            let session = self.f.session(day).await.unwrap();
            self.f.mark(session, client, Some("present")).await.unwrap();
            session
        }

        /// Ставит в outbox организации [org_id] событие [payload] в формате Kotlin и дожимает очередь.
        async fn deliver(&self, org_id: OrgId, payload: &Value) -> Uuid {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(org_id)
            .bind(payload["type"].as_str().unwrap())
            .bind(sqlx::types::Json(payload))
            .execute(&self.f.db.pool)
            .await
            .unwrap();
            self.workers().drain().await.unwrap();
            id
        }

        /// Доставляет событие [id] ещё раз, как после сбоя между обработкой и отметкой.
        async fn redeliver(&self, id: Uuid) {
            sqlx::query("UPDATE domain_events SET processed_at = NULL WHERE id = $1")
                .bind(id)
                .execute(&self.f.db.pool)
                .await
                .unwrap();
            self.workers().drain().await.unwrap();
        }

        /// Обработано ли событие [id] без ошибок.
        async fn processed(&self, id: Uuid) -> bool {
            sqlx::query_scalar(
                "SELECT processed_at IS NOT NULL AND last_error IS NULL FROM domain_events WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&self.f.db.pool)
            .await
            .unwrap()
        }
    }

    fn oct(day: i8) -> Date {
        date(2026, 10, day)
    }

    fn nov(day: i8) -> Date {
        date(2026, 11, day)
    }

    /// Эталон payload события [name], записанный Kotlin (`domain/testdata/events`).
    fn golden(name: &str) -> Value {
        let path = format!(
            "{}/../domain/testdata/events/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// `AttendanceMarked` в формате Kotlin: клиент [client] в занятии [session] отмечен «пришёл».
    fn marked(session: SessionId, client: ClientId) -> Value {
        let mut payload = golden("AttendanceMarked");
        payload["sessionId"] = json!(session);
        payload["clientId"] = json!(client);
        payload
    }

    fn active(membership: Membership) -> ActiveMembership {
        match membership {
            Membership::Active(it) => it,
            other => panic!("ожидался активный абонемент: {other:?}"),
        }
    }

    mod reconciliation {
        use super::*;

        #[tokio::test]
        async fn late_first_visit_reports_expiry_only_if_membership_stays_active() {
            let env = Env::new().await;
            env.enable_expiration_process().await;
            env.at(nov(20));

            for close_mode in [CloseMode::Manual, CloseMode::OnLastSession] {
                let client = env.f.client().await.unwrap();
                let id = env
                    .issue(client, |it| {
                        it.activation = Activation::OnFirstVisit(None);
                        it.close_mode = close_mode;
                        it.sessions = Some(1);
                    })
                    .await;
                let session_id = env.attended(client, oct(17)).await;
                reconcile(
                    &env.f.db.pool,
                    env.clock.as_ref(),
                    env.f.ctx.org_id,
                    session_id,
                    client,
                )
                .await
                .unwrap();
                assert_eq!(env.f.debit_rows(session_id, client).await.unwrap(), 1);

                if close_mode == CloseMode::Manual {
                    let membership = active(env.f.reload(id).await.unwrap());
                    assert_eq!(membership.end_date, nov(16));
                    assert_eq!(membership.terms.sessions_remaining, Some(0));
                    assert_eq!(
                        env.expiration(id).await,
                        (Some(env.clock.now().to_sqlx()), 1, 1)
                    );
                } else {
                    assert!(matches!(
                        env.f.reload(id).await.unwrap(),
                        Membership::Closed(_)
                    ));
                    assert_eq!(env.expiration(id).await, (None, 0, 0));
                    let mut conn = env.f.db.pool.acquire().await.unwrap();
                    assert!(
                        !read::memberships::due_memberships(&mut conn, env.clock.now())
                            .await
                            .unwrap()
                            .contains(&(env.f.ctx.org_id, id))
                    );
                }
            }
            assert_eq!(env.notifications().await, 0);
        }

        #[tokio::test]
        async fn session_completed_in_kotlin_format_debits_present_participant_once() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let other = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;
            let session = env.attended(client, oct(16)).await;
            env.f.mark(session, other, Some("absent")).await.unwrap();
            let mut payload = golden("SessionCompleted");
            payload["sessionId"] = json!(session);
            payload["participants"][0]["clientId"] = json!(client);
            payload["participants"][1]["clientId"] = json!(other);

            let event = env.deliver(env.f.ctx.org_id, &payload).await;
            env.redeliver(event).await;

            assert!(env.processed(event).await);
            assert_eq!(env.f.debited_from(session, client).await.unwrap(), Some(id));
            assert_eq!(env.f.debit_rows(session, client).await.unwrap(), 1);
            assert_eq!(env.f.debit_rows(session, other).await.unwrap(), 0);
            assert_eq!(
                env.f.reload(id).await.unwrap().terms().sessions_remaining,
                Some(7)
            );
            assert_eq!(
                env.f.event_kinds(id).await.unwrap(),
                ["ISSUED", "ACTIVATED", "DEBITED"]
            );
        }

        #[tokio::test]
        async fn attendance_changed_reverses_by_current_journal() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;
            let session = env.attended(client, oct(16)).await;
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            env.f.mark(session, client, None).await.unwrap();
            let mut changed = golden("AttendanceChanged");
            changed["sessionId"] = json!(session);
            changed["clientId"] = json!(client);

            let event = env.deliver(env.f.ctx.org_id, &changed).await;

            assert!(env.processed(event).await);
            assert_eq!(env.f.debited_from(session, client).await.unwrap(), None);
            assert_eq!(
                env.f.reload(id).await.unwrap().terms().sessions_remaining,
                Some(8)
            );
        }

        #[tokio::test]
        async fn exhausting_debit_notifies_and_reverse_opens_new_episode() {
            let env = Env::new().await;
            env.enable_expiration_process().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |it| it.sessions = Some(1)).await;
            let session = env.attended(client, oct(16)).await;

            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            assert_eq!(env.notifications().await, 1);
            assert_eq!(env.expiration(id).await, (None, 0, 0));
            assert!(
                active(env.f.reload(id).await.unwrap())
                    .close_notified_at
                    .is_some()
            );

            env.f.mark(session, client, Some("absent")).await.unwrap();
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            assert!(
                active(env.f.reload(id).await.unwrap())
                    .close_notified_at
                    .is_none()
            );

            env.f.mark(session, client, Some("present")).await.unwrap();
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            assert_eq!(env.notifications().await, 2);
            let recipient: Option<String> = sqlx::query_scalar(
                "SELECT payload->>'recipientId' FROM membership_events
                  WHERE membership_id = $1 AND kind = 'CLOSE_NOTIFIED' LIMIT 1",
            )
            .bind(id)
            .fetch_one(&env.f.db.pool)
            .await
            .unwrap();
            assert_eq!(recipient, Some(env.f.ctx.employee.id.to_string()));
        }

        #[tokio::test]
        async fn first_visit_activation_with_debts_creates_task_without_activating_session() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            env.attended(client, oct(1)).await;
            env.attended(client, oct(3)).await;
            let id = env
                .issue(client, |it| {
                    it.activation = Activation::OnFirstVisit(None);
                    it.issued_on = oct(5);
                })
                .await;
            env.at(oct(10));
            let activating = env.attended(client, oct(10)).await;

            env.deliver(env.f.ctx.org_id, &marked(activating, client))
                .await;

            assert_eq!(
                env.f.debited_from(activating, client).await.unwrap(),
                Some(id)
            );
            assert_eq!(
                env.tasks_of(client).await,
                [check_client_task_description(
                    athletica_core::lang::Lang::Ru,
                    "8 занятий",
                    2
                )]
            );
        }

        #[tokio::test]
        async fn first_visit_without_other_debts_creates_no_task() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            env.issue(client, |it| {
                it.activation = Activation::OnFirstVisit(None);
                it.issued_on = oct(5);
            })
            .await;
            env.at(oct(10));
            let session = env.attended(client, oct(10)).await;

            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;

            assert!(env.tasks_of(client).await.is_empty());
        }

        #[tokio::test]
        async fn event_of_other_org_does_not_touch_its_session() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            env.issue(client, |_| {}).await;
            let session = env.attended(client, oct(16)).await;
            let (other, _) = env.f.other_org().await.unwrap();

            let event = env.deliver(other.org_id, &marked(session, client)).await;

            assert!(env.processed(event).await);
            assert_eq!(env.f.debit_rows(session, client).await.unwrap(), 0);
        }

        #[tokio::test]
        async fn failure_rolls_back_debit_and_event_is_retried() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |it| it.sessions = Some(1)).await;
            let session = env.attended(client, oct(16)).await;
            sqlx::query("UPDATE memberships SET duration_unit = 'WEEKS' WHERE id = $1")
                .bind(id)
                .execute(&env.f.db.pool)
                .await
                .unwrap();

            let event = env
                .deliver(env.f.ctx.org_id, &marked(session, client))
                .await;

            assert!(!env.processed(event).await);
            assert_eq!(env.f.debit_rows(session, client).await.unwrap(), 0);
            let (remaining, retries): (i32, i32) = sqlx::query_as(
                "SELECT m.sessions_remaining, e.retry_count FROM memberships m, domain_events e
                  WHERE m.id = $1 AND e.id = $2",
            )
            .bind(id)
            .bind(event)
            .fetch_one(&env.f.db.pool)
            .await
            .unwrap();
            assert_eq!((remaining, retries), (1, 1));
        }

        #[tokio::test]
        async fn parallel_reconciliations_of_one_participation_debit_once() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;
            let session = env.attended(client, oct(16)).await;
            let (db, org_id) = (&env.f.db.pool, env.f.ctx.org_id);

            let (first, second) = tokio::join!(
                reconcile(db, env.clock.as_ref(), org_id, session, client),
                reconcile(db, env.clock.as_ref(), org_id, session, client),
            );

            first.unwrap();
            second.unwrap();
            assert_eq!(env.f.debit_rows(session, client).await.unwrap(), 1);
            assert_eq!(
                env.f.reload(id).await.unwrap().terms().sessions_remaining,
                Some(7)
            );
        }
    }

    mod scheduler {
        use super::*;

        #[tokio::test]
        async fn on_date_is_activated_when_the_date_comes_by_system() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env
                .issue(client, |it| it.activation = Activation::OnDate(oct(20)))
                .await;

            env.at(oct(19));
            env.pass().await;
            assert!(matches!(
                env.f.reload(id).await.unwrap(),
                Membership::Inactive(_)
            ));

            env.at(oct(20));
            env.pass().await;
            assert_eq!(active(env.f.reload(id).await.unwrap()).start_date, oct(20));
            let (actor, reason): (Option<EmployeeId>, String) = sqlx::query_as(
                "SELECT actor_id, payload->>'reason' FROM membership_events
                  WHERE membership_id = $1 AND kind = 'ACTIVATED'",
            )
            .bind(id)
            .fetch_one(&env.f.db.pool)
            .await
            .unwrap();
            assert_eq!(actor, None);
            assert_eq!(
                reason,
                serde_json::to_value(ActivationReason::OnDate).unwrap()
            );
        }

        #[tokio::test]
        async fn first_visit_is_activated_by_deadline_only() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let with_deadline = env
                .issue(client, |it| {
                    it.activation = Activation::OnFirstVisit(Some(oct(25)))
                })
                .await;
            let without = env
                .issue(client, |it| it.activation = Activation::OnFirstVisit(None))
                .await;

            env.at(oct(25));
            env.pass().await;

            assert_eq!(
                active(env.f.reload(with_deadline).await.unwrap()).start_date,
                oct(25)
            );
            let reason: String = sqlx::query_scalar(
                "SELECT payload->>'reason' FROM membership_events
                  WHERE membership_id = $1 AND kind = 'ACTIVATED'",
            )
            .bind(with_deadline)
            .fetch_one(&env.f.db.pool)
            .await
            .unwrap();
            assert_eq!(reason, "ON_DEADLINE");
            env.at(date(2027, 10, 25));
            env.pass().await;
            assert!(matches!(
                env.f.reload(without).await.unwrap(),
                Membership::Inactive(_)
            ));
        }

        #[tokio::test]
        async fn expiry_is_reported_once_the_day_after_end_by_org_local_date() {
            let env = Env::new().await;
            env.enable_expiration_process().await;
            sqlx::query("UPDATE organizations SET timezone = 'Asia/Yekaterinburg' WHERE id = $1")
                .bind(env.f.ctx.org_id)
                .execute(&env.f.db.pool)
                .await
                .unwrap();
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;

            env.clock.set("2026-11-15T18:59:00Z".parse().unwrap());
            env.pass().await;
            assert_eq!(env.expiration(id).await, (None, 0, 0));

            env.clock.set("2026-11-15T19:00:00Z".parse().unwrap());
            tokio::join!(env.pass(), env.pass());
            assert_eq!(
                env.expiration(id).await,
                (Some(env.clock.now().to_sqlx()), 1, 1)
            );
            let mut conn = env.f.db.pool.acquire().await.unwrap();
            assert!(
                read::memberships::due_memberships(&mut conn, env.clock.now())
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert!(matches!(
                env.f.reload(id).await.unwrap(),
                Membership::Active(_)
            ));
            while domain::business_processes::runs::run_one(&env.f.db.pool, env.clock.now())
                .await
                .unwrap()
            {}
            let Membership::Closed(closed) = env.f.reload(id).await.unwrap() else {
                panic!("абонемент должен быть закрыт бизнес-процессом");
            };
            assert_eq!(closed.close_reason, CloseReason::BusinessProcess);
            assert_eq!(closed.closed_on, nov(16));
            assert_eq!(env.notifications().await, 0);

            env.at(nov(17));
            let session = env.attended(client, nov(15)).await;
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            assert_eq!(env.f.debited_from(session, client).await.unwrap(), None);
            let mut conn = env.f.db.pool.acquire().await.unwrap();
            let unpaid = read::memberships::unpaid_sessions((&env.f.ctx).into(), &mut conn, id)
                .await
                .unwrap();
            assert_eq!(unpaid.sessions.len(), 1);
            assert_eq!(unpaid.sessions[0].session_id, session);
        }

        #[tokio::test]
        async fn expired_freeze_is_cleared() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;
            env.f.set_freeze(id, oct(18), oct(20)).await.unwrap();

            env.at(oct(21));
            env.pass().await;

            assert_eq!(active(env.f.reload(id).await.unwrap()).freeze, None);
            assert!(
                env.f
                    .event_kinds(id)
                    .await
                    .unwrap()
                    .contains(&"UNFROZEN".to_owned())
            );
        }

        #[tokio::test]
        async fn expiry_is_reported_after_exhaustion_notification() {
            let env = Env::new().await;
            env.enable_expiration_process().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |_| {}).await;
            env.f.set_remaining(id, 0).await.unwrap();

            env.at(nov(15));
            env.pass().await;
            assert_eq!(env.expiration(id).await, (None, 0, 0));
            assert_eq!(env.notifications().await, 1);

            env.at(nov(16));
            env.pass().await;
            let reported_on = env.clock.now().to_sqlx();
            env.at(nov(20));
            env.pass().await;

            assert_eq!(env.expiration(id).await, (Some(reported_on), 1, 1));
            assert!(
                active(env.f.reload(id).await.unwrap())
                    .close_notified_at
                    .is_some()
            );
            assert_eq!(env.notifications().await, 1);
            assert_eq!(
                env.f.event_kinds(id).await.unwrap(),
                ["ISSUED", "ACTIVATED", "CLOSE_NOTIFIED"]
            );
        }

        #[tokio::test]
        async fn on_last_session_with_expired_term_reports_without_fixed_notification() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env
                .issue(client, |it| it.close_mode = CloseMode::OnLastSession)
                .await;
            env.f.set_remaining(id, 2).await.unwrap();

            env.at(nov(16));
            env.pass().await;

            assert!(matches!(
                env.f.reload(id).await.unwrap(),
                Membership::Active(_)
            ));
            assert_eq!(
                env.expiration(id).await,
                (Some(env.clock.now().to_sqlx()), 1, 0)
            );
            assert_eq!(env.notifications().await, 0);
        }

        #[tokio::test]
        async fn manual_membership_exhausted_after_expiry_does_not_notify() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |it| it.sessions = Some(1)).await;
            let session = env.attended(client, nov(15)).await;

            env.at(nov(16));
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            env.pass().await;

            assert_eq!(env.f.debited_from(session, client).await.unwrap(), Some(id));
            assert!(
                active(env.f.reload(id).await.unwrap())
                    .close_notified_at
                    .is_none()
            );
            assert_eq!(env.notifications().await, 0);
            assert_eq!(
                env.f.event_kinds(id).await.unwrap(),
                ["ISSUED", "ACTIVATED", "DEBITED"]
            );
        }

        #[tokio::test]
        async fn expiry_of_unlimited_membership_without_issuer_is_reported() {
            let env = Env::new().await;
            env.enable_expiration_process().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |it| it.sessions = None).await;
            sqlx::query("UPDATE memberships SET issued_by = NULL WHERE id = $1")
                .bind(id)
                .execute(&env.f.db.pool)
                .await
                .unwrap();

            env.at(nov(16));
            env.pass().await;

            assert!(
                active(env.f.reload(id).await.unwrap())
                    .close_notified_at
                    .is_none()
            );
            assert_eq!(
                env.expiration(id).await,
                (Some(env.clock.now().to_sqlx()), 1, 1)
            );
            assert_eq!(env.notifications().await, 0);
        }

        #[tokio::test]
        async fn exhaustion_does_not_notify_a_blocked_issuer() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let id = env.issue(client, |it| it.sessions = Some(1)).await;
            sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
                .bind(env.clock.now().to_sqlx())
                .bind(env.f.ctx.employee.id)
                .execute(&env.f.db.pool)
                .await
                .unwrap();
            let session = env.attended(client, oct(16)).await;
            env.deliver(env.f.ctx.org_id, &marked(session, client))
                .await;
            env.pass().await;

            assert_eq!(env.f.debited_from(session, client).await.unwrap(), Some(id));
            assert_eq!(env.notifications().await, 0);
            assert_eq!(
                active(env.f.reload(id).await.unwrap()).close_notified_at,
                None
            );
        }

        #[tokio::test]
        async fn repeated_pass_changes_nothing() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let ids = [
                env.issue(client, |it| it.activation = Activation::OnDate(oct(20)))
                    .await,
                env.issue(client, |it| it.close_mode = CloseMode::OnLastSession)
                    .await,
                env.issue(client, |it| it.sessions = None).await,
            ];

            env.at(nov(16));
            env.pass().await;
            let mut before = Vec::new();
            for id in ids {
                before.push(env.f.event_kinds(id).await.unwrap());
            }
            env.pass().await;

            for (id, kinds) in ids.into_iter().zip(before) {
                assert_eq!(env.f.event_kinds(id).await.unwrap(), kinds);
            }
            assert_eq!(env.notifications().await, 0);
        }

        #[tokio::test]
        async fn background_activation_creates_task_only_with_debts() {
            let env = Env::new().await;
            let indebted = env.f.client().await.unwrap();
            env.attended(indebted, oct(10)).await;
            env.attended(indebted, oct(11)).await;
            env.issue(indebted, |it| it.activation = Activation::OnDate(oct(20)))
                .await;
            let clean = env.f.client().await.unwrap();
            env.issue(clean, |it| it.activation = Activation::OnDate(oct(20)))
                .await;

            env.at(oct(20));
            env.pass().await;

            assert_eq!(
                env.tasks_of(indebted).await,
                [check_client_task_description(
                    athletica_core::lang::Lang::Ru,
                    "8 занятий",
                    2
                )]
            );
            assert!(env.tasks_of(clean).await.is_empty());
        }

        #[tokio::test]
        async fn failure_of_one_membership_does_not_stop_others() {
            let env = Env::new().await;
            let client = env.f.client().await.unwrap();
            let broken = env.issue(client, |_| {}).await;
            let id = env.issue(client, |_| {}).await;
            sqlx::query("UPDATE memberships SET duration_unit = 'WEEKS' WHERE id = $1")
                .bind(broken)
                .execute(&env.f.db.pool)
                .await
                .unwrap();

            env.at(nov(16));
            env.pass().await;

            assert_eq!(env.expiration(broken).await, (None, 0, 0));
            assert_eq!(
                env.expiration(id).await,
                (Some(env.clock.now().to_sqlx()), 1, 0)
            );
        }
    }
}
