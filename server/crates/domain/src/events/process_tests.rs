//! Фиксация событий истечения и запусков при переключении активного процесса.

use std::time::Duration;

use athletica_core::auth::{EmployeeCtx, SystemCtx};
use athletica_core::ids::{BusinessProcessId, BusinessProcessNodeId, BusinessProcessVersionId};
use athletica_core::permissions::UserPermission;
use athletica_core::testing::TestDb;
use serde_json::{Value, json};

use super::*;
use crate::business_processes::{drafts::Draft, publication, templates};

const NOW: Timestamp = Timestamp::constant(1_790_000_000, 0);

/// Организация с редактором процессов и системным контекстом публикации событий.
async fn actors(db: &TestDb) -> (EmployeeCtx, SystemCtx) {
    let mut ctx = db.ctx().await.unwrap();
    ctx.employee
        .permissions
        .granted
        .insert(UserPermission::CanManageBusinessProcesses);
    db.insert_employee(&ctx).await.unwrap();
    let system = SystemCtx {
        org_id: ctx.org_id,
        currency: ctx.currency,
    };
    (ctx, system)
}

/// Подготавливает готовый к публикации черновик.
async fn draft(db: &TestDb, ctx: &EmployeeCtx, template: templates::Template) -> Draft {
    templates::install_template(
        ctx.into(),
        &mut db.pool.acquire().await.unwrap(),
        template,
        ctx.lang,
    )
    .await
    .unwrap()
}

/// Публикует черновик с ожидаемой ревизией назначения в переданной транзакции.
async fn activate(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    draft: &Draft,
    binding_revision: i64,
) -> publication::Publication {
    publication::publish(ctx, tx, draft.id, draft.revision, binding_revision, NOW)
        .await
        .unwrap()
}

/// Истечение с произвольным идентификатором абонемента.
async fn expire(tx: &mut Transaction<'_, Postgres>, system: &SystemCtx) -> MembershipId {
    let membership_id = MembershipId::generate();
    publish(
        system.into(),
        tx,
        &DomainEvent::MembershipExpired { membership_id },
        NOW,
    )
    .await
    .unwrap();
    membership_id
}

/// Сохранённое событие и метаданные его запуска, если процесс действовал.
#[derive(sqlx::FromRow)]
struct Expiration {
    payload: Value,
    process_id: Option<BusinessProcessId>,
    version_id: Option<BusinessProcessVersionId>,
    state: Option<String>,
    current_node_id: Option<BusinessProcessNodeId>,
    created_at: Option<jiff_sqlx::Timestamp>,
    scheduled_on_publish: Option<bool>,
}

/// Ищет запись события вместе с запуском по идентификатору абонемента в payload.
async fn expiration(db: &TestDb, id: MembershipId) -> Option<Expiration> {
    sqlx::query_as(
        "SELECT e.payload, r.process_id, r.version_id, r.state, r.current_node_id,
                r.created_at, r.next_attempt_at = e.created_at AS scheduled_on_publish
         FROM domain_events e LEFT JOIN business_process_runs r
              ON (r.org_id, r.source_event_id) = (e.org_id, e.id)
         WHERE e.event_type = 'MembershipExpired' AND e.payload->>'membershipId' = $1",
    )
    .bind(id.0.to_string())
    .fetch_optional(&db.pool)
    .await
    .unwrap()
}

/// Проверяет закреплённые метаданные, дату истории и немедленную готовность по времени БД.
async fn assert_ready(
    db: &TestDb,
    membership_id: MembershipId,
    draft: &Draft,
    version_id: BusinessProcessVersionId,
) {
    let expiration = expiration(db, membership_id).await.unwrap();
    assert_eq!(
        expiration.payload,
        json!({ "type": "MembershipExpired", "membershipId": membership_id })
    );
    assert_eq!(expiration.process_id, Some(draft.id));
    assert_eq!(expiration.version_id, Some(version_id));
    assert_eq!(expiration.current_node_id, draft.definition.start_node_id);
    assert_eq!(expiration.state.as_deref(), Some("READY"));
    assert_eq!(expiration.created_at.unwrap().to_jiff(), NOW);
    assert_eq!(expiration.scheduled_on_publish, Some(true));
}

/// Идентификатор соединения, удерживаемого открытой транзакцией.
async fn backend_pid(tx: &mut Transaction<'_, Postgres>) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await
        .unwrap()
}

/// Ждёт подтверждения PostgreSQL, что [waiter] заблокирован транзакцией [blocker].
async fn wait_until_blocked(db: &TestDb, waiter: i32, blocker: i32) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT $2 = ANY(pg_blocking_pids($1))")
                .bind(waiter)
                .bind(blocker)
                .fetch_one(&db.pool)
                .await
                .unwrap();
            if waiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("транзакция должна ждать освобождения назначения");
}

#[tokio::test]
async fn switching_binding_waits_for_event_transaction_and_keeps_its_version() {
    let db = TestDb::new().await.unwrap();
    let (ctx, system) = actors(&db).await;
    let first = draft(&db, &ctx, templates::Template::ReviewRemaining).await;
    let second = draft(&db, &ctx, templates::Template::CloseExpired).await;
    let mut tx = db.pool.begin().await.unwrap();
    let previous = activate(&ctx, &mut tx, &first, 0).await;
    tx.commit().await.unwrap();

    let mut event_tx = db.pool.begin().await.unwrap();
    let event_pid = backend_pid(&mut event_tx).await;
    let first_membership = expire(&mut event_tx, &system).await;
    assert!(expiration(&db, first_membership).await.is_none());

    let mut switch_tx = db.pool.begin().await.unwrap();
    let switch_pid = backend_pid(&mut switch_tx).await;
    let switch = async {
        let next = activate(&ctx, &mut switch_tx, &second, previous.binding_revision).await;
        switch_tx.commit().await.unwrap();
        next
    };
    let release_event = async {
        wait_until_blocked(&db, switch_pid, event_pid).await;
        event_tx.commit().await.unwrap();
    };
    let (next, ()) = tokio::join!(switch, release_event);

    let mut tx = db.pool.begin().await.unwrap();
    let second_membership = expire(&mut tx, &system).await;
    tx.commit().await.unwrap();
    assert_ready(&db, first_membership, &first, previous.version_id).await;
    assert_ready(&db, second_membership, &second, next.version_id).await;
}

#[tokio::test]
async fn event_transaction_waits_for_switch_and_pins_the_new_version() {
    let db = TestDb::new().await.unwrap();
    let (ctx, system) = actors(&db).await;
    let mut draft = draft(&db, &ctx, templates::Template::ReviewRemaining).await;
    let mut tx = db.pool.begin().await.unwrap();
    let previous = activate(&ctx, &mut tx, &draft, 0).await;
    tx.commit().await.unwrap();

    draft.revision = previous.draft_revision;
    let mut switch_tx = db.pool.begin().await.unwrap();
    let switch_pid = backend_pid(&mut switch_tx).await;
    let next = activate(&ctx, &mut switch_tx, &draft, previous.binding_revision).await;
    let mut event_tx = db.pool.begin().await.unwrap();
    let event_pid = backend_pid(&mut event_tx).await;
    let event = async {
        let membership_id = expire(&mut event_tx, &system).await;
        event_tx.commit().await.unwrap();
        membership_id
    };
    let release_switch = async {
        wait_until_blocked(&db, event_pid, switch_pid).await;
        switch_tx.commit().await.unwrap();
    };
    let (membership_id, ()) = tokio::join!(event, release_switch);

    assert_ready(&db, membership_id, &draft, next.version_id).await;
}

#[tokio::test]
async fn rollback_removes_event_and_run_and_disabled_binding_never_creates_run() {
    let db = TestDb::new().await.unwrap();
    let (ctx, system) = actors(&db).await;
    let mut draft = draft(&db, &ctx, templates::Template::ReviewRemaining).await;
    let mut tx = db.pool.begin().await.unwrap();
    let active = activate(&ctx, &mut tx, &draft, 0).await;
    tx.commit().await.unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    let rolled_back = expire(&mut tx, &system).await;
    tx.rollback().await.unwrap();
    assert!(expiration(&db, rolled_back).await.is_none());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM business_process_runs")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    let mut tx = db.pool.begin().await.unwrap();
    let before_disable = expire(&mut tx, &system).await;
    tx.commit().await.unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    let disabled_revision = publication::disable(&ctx, &mut tx, draft.id, active.binding_revision)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    let while_disabled = expire(&mut tx, &system).await;
    tx.commit().await.unwrap();
    assert_eq!(expiration(&db, while_disabled).await.unwrap().state, None);

    let mut tx = db.pool.begin().await.unwrap();
    draft.revision = active.draft_revision;
    let reactivated = activate(&ctx, &mut tx, &draft, disabled_revision).await;
    let after_reactivation = expire(&mut tx, &system).await;
    tx.commit().await.unwrap();
    assert_ne!(active.version_id, reactivated.version_id);
    assert_ready(&db, before_disable, &draft, active.version_id).await;
    assert_ready(&db, after_reactivation, &draft, reactivated.version_id).await;
    assert_eq!(expiration(&db, while_disabled).await.unwrap().state, None);
}

#[tokio::test]
async fn run_insert_error_aborts_event_publication() {
    let db = TestDb::new().await.unwrap();
    let (ctx, system) = actors(&db).await;
    let draft = draft(&db, &ctx, templates::Template::ReviewRemaining).await;
    let mut tx = db.pool.begin().await.unwrap();
    activate(&ctx, &mut tx, &draft, 0).await;
    tx.commit().await.unwrap();

    sqlx::query("ALTER TABLE business_process_runs ADD CONSTRAINT reject_new_run CHECK (false)")
        .execute(&db.pool)
        .await
        .unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    let membership_id = MembershipId::generate();
    let error = publish(
        Actor::System(&system),
        &mut tx,
        &DomainEvent::MembershipExpired { membership_id },
        NOW,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        error,
        AppError::ConstraintViolation { constraint: Some(name), .. } if name == "reject_new_run"
    ));
    tx.rollback().await.unwrap();
    assert!(expiration(&db, membership_id).await.is_none());
}
