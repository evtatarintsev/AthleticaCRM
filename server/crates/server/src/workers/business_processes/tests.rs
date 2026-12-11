//! Интеграционные проверки штатных воркеров бизнес-процессов на PostgreSQL.

use athletica_core::enums::ContactType;
use athletica_core::ids::{BusinessProcessNodeId, BusinessProcessRunId};
use domain::business_processes::{EventType, drafts, publication};
use domain::events::{self, DomainEvent};
use domain::testing::{Issue, MembershipFixture, MessagingFixture};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use super::super::Workers;
use super::super::testing::{SettableClock, StubMailbox};
use super::*;

/// Предметное время публикации и исполнения, сильно отстающее от часов очередей.
const PAST: Timestamp = Timestamp::constant(946_684_800, 0);
/// Предметное время, опережающее даже будущий технический повтор.
const FUTURE: Timestamp = Timestamp::constant(4_102_444_800, 0);
/// Предел ожидания рабочего прохода и восстановления.
const TEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Действие, оставляющее проверяемый локальный эффект.
fn task(id: BusinessProcessNodeId, next: BusinessProcessNodeId) -> Value {
    json!({
        "type": "task_create", "id": id, "next": next,
        "title": [{ "type": "text", "text": "Проверить абонемент" }],
        "description": [], "assignee": { "type": "unassigned" },
    })
}

/// Действие, проверяющее передачу между исполнителем и почтовой очередью.
fn email(id: BusinessProcessNodeId, next: BusinessProcessNodeId) -> Value {
    json!({
        "type": "email_send", "id": id, "next": next,
        "recipient": { "type": "client_primary_email" },
        "subject": [{ "type": "text", "text": "Абонемент" }],
        "text": [{ "type": "text", "text": "Проверьте абонемент" }],
    })
}

/// Создаёт запуск событием истечения после штатной публикации графа.
async fn publish_run(
    fixture: &MembershipFixture,
    ids: &[BusinessProcessNodeId],
    actions: impl IntoIterator<Item = Value>,
    now: Timestamp,
) -> anyhow::Result<BusinessProcessRunId> {
    let pool = &fixture.db.pool;
    let mut tx = pool.begin().await?;
    let mut nodes = vec![json!({ "type": "start", "id": ids[0], "next": ids[1] })];
    nodes.extend(actions);
    nodes.push(json!({ "type": "end", "id": ids[ids.len() - 1] }));
    let draft = drafts::create_draft(
        &fixture.ctx,
        &mut tx,
        "Истечение абонемента".to_owned().try_into()?,
        EventType::MembershipExpired,
    )
    .await?;
    let draft = drafts::save_draft(
        &fixture.ctx,
        &mut tx,
        drafts::SaveDraft {
            id: draft.id,
            expected_revision: draft.revision,
            name: draft.name.try_into()?,
            definition: serde_json::from_value(json!({
                "schemaVersion": 1, "eventType": "MembershipExpired",
                "startNodeId": ids[0], "nodes": nodes,
            }))?,
            layout: draft.layout,
        },
    )
    .await?;
    publication::publish(&fixture.ctx, &mut tx, draft.id, draft.revision, 0, now).await?;
    tx.commit().await?;
    enqueue_run(fixture, now).await
}

/// Публикует истечение нового абонемента для уже активной версии графа.
async fn enqueue_run(
    fixture: &MembershipFixture,
    now: Timestamp,
) -> anyhow::Result<BusinessProcessRunId> {
    let client = fixture.client().await?;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let pool = &fixture.db.pool;
    MessagingFixture::new(pool)
        .contact(
            fixture.ctx.org_id,
            client,
            ContactType::Email,
            "client@example.org",
        )
        .await;
    let mut tx = pool.begin().await?;
    events::publish(
        (&fixture.system).into(),
        &mut tx,
        &DomainEvent::MembershipExpired {
            membership_id: membership,
        },
        now,
    )
    .await?;
    let run = sqlx::query_scalar(
        "SELECT r.id FROM business_process_runs r JOIN domain_events e ON e.id = r.source_event_id
         WHERE r.org_id = $1 AND e.payload->>'membershipId' = $2",
    )
    .bind(fixture.ctx.org_id)
    .bind(membership.to_string())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(run)
}

/// Читает сохранённое состояние запуска.
async fn state(pool: &PgPool, id: BusinessProcessRunId) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT state FROM business_process_runs WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
}

/// Один drain покрывает предельную длину графа и подтверждения каждого письма.
#[tokio::test]
async fn drain_finishes_a_published_chain_of_one_hundred_nodes() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    let ids: [_; 100] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    // Каждый почтовый узел требует второго прохода для подтверждения SMTP.
    let actions = ids[1..].windows(2).map(|pair| email(pair[0], pair[1]));
    let run = publish_run(&fixture, &ids, actions, PAST).await?;
    let mailbox = Arc::new(StubMailbox::default());
    let workers = Workers::new(pool.clone(), SettableClock::new(PAST), mailbox.clone());

    workers.drain().await?;

    assert_eq!(state(pool, run).await?, "SUCCEEDED");
    let completed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM business_process_steps
         WHERE run_id = $1 AND state = 'SUCCEEDED' AND attempt_count = 1 AND finished_at = $2",
    )
    .bind(run)
    .bind(PAST.to_sqlx())
    .fetch_one(pool)
    .await?;
    assert_eq!(completed, 100);
    assert_eq!(mailbox.sent().len(), 98);
    Ok(())
}

/// Две предельные цепочки с почтовыми подтверждениями превышают бюджет одного вызова.
#[tokio::test]
async fn drain_reports_an_exhausted_budget_and_resumes_two_maximum_chains() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    let ids: [_; 100] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    let actions = std::iter::once(email(ids[1], ids[2]))
        .chain(ids[2..].windows(2).map(|pair| task(pair[0], pair[1])));
    let first = publish_run(&fixture, &ids, actions, PAST).await?;
    let second = enqueue_run(&fixture, PAST).await?;
    let workers = Workers::new(
        pool.clone(),
        SettableClock::new(PAST),
        Arc::new(StubMailbox::default()),
    );

    assert_eq!(
        workers.drain().await.unwrap_err().code(),
        "TEST_DRAIN_LIMIT"
    );
    assert!(
        [state(pool, first).await?, state(pool, second).await?]
            .iter()
            .any(|state| state == "READY")
    );

    workers.drain().await?;
    assert_eq!(state(pool, first).await?, "SUCCEEDED");
    assert_eq!(state(pool, second).await?, "SUCCEEDED");
    Ok(())
}

/// Новый экземпляр воркеров продолжает ожидающий шаг и сохраняет локальный эффект первого.
#[tokio::test]
async fn started_worker_resumes_waiting_email_after_restart() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    let ids = std::array::from_fn::<_, 4, _>(|_| BusinessProcessNodeId::generate());
    let run = publish_run(
        &fixture,
        &ids,
        [task(ids[1], ids[2]), email(ids[2], ids[3])],
        PAST,
    )
    .await?;

    {
        let workers = Workers::new(
            pool.clone(),
            SettableClock::new(PAST),
            Arc::new(StubMailbox::failing()),
        );
        timeout(TEST_TIMEOUT, workers.drain()).await??;
        assert_eq!(state(pool, run).await?, "WAITING_EMAIL");
    }

    let before = sqlx::query_as::<_, (uuid::Uuid, i32)>(
        "SELECT id, attempt_count FROM org_emails WHERE status = 'PENDING'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(before.1, 1);
    sqlx::query("UPDATE org_emails SET next_attempt_at = DEFAULT WHERE id = $1")
        .bind(before.0)
        .execute(pool)
        .await?;

    let restarted_pool = PgPool::connect_with((*pool.connect_options()).clone()).await?;
    let mailbox = Arc::new(StubMailbox::default());
    let workers = Arc::new(Workers::new(
        restarted_pool.clone(),
        SettableClock::new(FUTURE),
        mailbox.clone(),
    ));
    let mut running = workers.start(false);
    timeout(TEST_TIMEOUT, async {
        while state(pool, run).await? != "SUCCEEDED" {
            sleep(Duration::from_millis(10)).await;
        }
        Ok::<_, sqlx::Error>(())
    })
    .await??;
    running.shutdown().await;
    restarted_pool.close().await;

    let after = sqlx::query_as::<_, (uuid::Uuid, i32)>(
        "SELECT id, attempt_count FROM org_emails WHERE status = 'SENT'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(after, (before.0, 2));
    assert_eq!(mailbox.sent().len(), 1);
    let task_count: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(pool)
        .await?;
    assert_eq!(task_count, 1);
    Ok(())
}

/// Перевод предметных часов не ускоряет технический повтор.
#[tokio::test]
async fn drain_leaves_a_retry_scheduled_after_database_time() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    let ids = std::array::from_fn::<_, 3, _>(|_| BusinessProcessNodeId::generate());
    let run = publish_run(&fixture, &ids, [task(ids[1], ids[2])], FUTURE).await?;
    let scheduled: jiff_sqlx::Timestamp = sqlx::query_scalar(
        "UPDATE business_process_runs SET next_attempt_at = now() + interval '1 hour' WHERE id = $1
         RETURNING next_attempt_at",
    )
    .bind(run)
    .fetch_one(pool)
    .await?;
    assert!(scheduled.to_jiff() < FUTURE);
    let workers = Workers::new(
        pool.clone(),
        SettableClock::new(FUTURE),
        Arc::new(StubMailbox::default()),
    );

    timeout(TEST_TIMEOUT, workers.drain()).await??;

    assert_eq!(state(pool, run).await?, "READY");
    let steps: i64 =
        sqlx::query_scalar("SELECT count(*) FROM business_process_steps WHERE run_id = $1")
            .bind(run)
            .fetch_one(pool)
            .await?;
    assert_eq!(steps, 0);
    Ok(())
}
