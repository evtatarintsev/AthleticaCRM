use super::*;
use athletica_core::ids::UserId;

async fn step(
    f: &MembershipFixture,
    membership_id: MembershipId,
) -> (BusinessProcessRunId, BusinessProcessStepId) {
    sqlx::query_as(
        "WITH process AS (
            INSERT INTO business_processes (org_id, event_type, name, draft_definition, draft_layout)
            VALUES ($1, 'MembershipExpired', 'Истечение', '{}', '{}') RETURNING id, event_type
         ), node AS (
            SELECT gen_random_uuid() AS id
         ), version AS (
            INSERT INTO business_process_versions
                (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
            SELECT $1, process.id, event_type, 1, node.id,
                   jsonb_build_object('startNodeId', node.id), '{}', '2026-10-16 12:00+00'
            FROM process, node RETURNING id, process_id, event_type, start_node_id, published_at
         ), event AS (
            INSERT INTO domain_events (id, org_id, event_type, payload, created_at)
            SELECT gen_random_uuid(), $1, event_type,
                   jsonb_build_object('type', event_type, 'membershipId', $2::uuid), published_at
            FROM version RETURNING id, created_at
         ), run AS (
            INSERT INTO business_process_runs
                (org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
            SELECT $1, event.id, process_id, version.id, 'READY', start_node_id, created_at
            FROM event, version RETURNING id, current_node_id, created_at
         )
         INSERT INTO business_process_steps (org_id, run_id, node_id, state, started_at)
         SELECT $1, id, current_node_id, 'PENDING', created_at FROM run
         RETURNING run_id, id",
    )
    .bind(f.ctx.org_id)
    .bind(membership_id)
    .fetch_one(&f.db.pool)
    .await
    .unwrap()
}

async fn snapshot(f: &MembershipFixture, id: MembershipId) -> (Value, i64, i64) {
    sqlx::query_as(
        "SELECT to_jsonb(m),
                (SELECT count(*) FROM membership_events WHERE membership_id = m.id),
                (SELECT count(*) FROM audit_logs WHERE entity_type = 'membership' AND entity_id = m.id)
         FROM memberships m WHERE m.id = $1",
    )
    .bind(id)
    .fetch_one(&f.db.pool)
    .await
    .unwrap()
}

async fn assert_link(
    f: &MembershipFixture,
    id: MembershipId,
    action: &str,
    run_id: BusinessProcessRunId,
    step_id: BusinessProcessStepId,
    payload: Value,
) {
    let history: (Option<EmployeeId>, BusinessProcessStepId, Value) = sqlx::query_as(
        "SELECT actor_id, business_process_step_id, payload FROM membership_events
         WHERE membership_id = $1 AND kind = $2",
    )
    .bind(id)
    .bind(action)
    .fetch_one(&f.db.pool)
    .await
    .unwrap();
    assert_eq!(history, (None, step_id, payload.clone()));

    let (user_id, username, data): (Option<UserId>, String, Value) = sqlx::query_as(
        "SELECT user_id, username, data FROM audit_logs
         WHERE entity_type = 'membership' AND entity_id = $1 AND data ->> 'action' = $2",
    )
    .bind(id)
    .bind(action)
    .fetch_one(&f.db.pool)
    .await
    .unwrap();
    assert_eq!(user_id, None);
    assert_eq!(username, i18n::memberships::AUDIT_SYSTEM_ACTOR.ru);
    assert_eq!(data["businessProcessRunId"], json!(run_id));
    assert_eq!(data["businessProcessStepId"], json!(step_id));
    for (field, value) in payload.as_object().unwrap() {
        assert_eq!(&data[field], value);
    }
}

async fn close_step(
    f: &MembershipFixture,
    id: MembershipId,
    step_id: BusinessProcessStepId,
    today: Date,
) -> Result<ClosedMembership, AppError> {
    let mut tx = f.db.pool.begin().await.unwrap();
    let result = by_id((&f.system).into(), &mut tx, id)
        .await?
        .close_by_business_process(&f.system, &mut tx, step_id, today)
        .await;
    if result.is_ok() {
        tx.commit().await.unwrap();
    } else {
        tx.rollback().await.unwrap();
    }
    result
}

async fn extend_step(
    f: &MembershipFixture,
    id: MembershipId,
    step_id: BusinessProcessStepId,
    today: Date,
    reason: &str,
) -> Result<ActiveMembership, AppError> {
    let mut tx = f.db.pool.begin().await.unwrap();
    let result = by_id((&f.system).into(), &mut tx, id)
        .await?
        .extend_by_business_process(
            &f.system,
            &mut tx,
            step_id,
            PositiveInt::try_from(7).unwrap(),
            reason,
            today,
        )
        .await;
    if result.is_ok() {
        tx.commit().await.unwrap();
    } else {
        tx.rollback().await.unwrap();
    }
    result
}

#[tokio::test]
async fn closing_records_the_system_reason_and_step_and_rejects_final_membership() {
    let f = MembershipFixture::new().await.unwrap();
    let id = issued(&f, f.client().await.unwrap()).await;
    let (run_id, step_id) = step(&f, id).await;

    close_step(&f, id, step_id, TODAY).await.unwrap();
    let closed = closed(f.reload(id).await.unwrap());
    assert_eq!(closed.close_reason, CloseReason::BusinessProcess);
    assert_eq!(closed.closed_on, TODAY);
    assert_link(
        &f,
        id,
        "CLOSED",
        run_id,
        step_id,
        json!({"reason": "BUSINESS_PROCESS", "closedOn": TODAY.to_string()}),
    )
    .await;

    let before = snapshot(&f, id).await;
    assert_eq!(
        code(close_step(&f, id, step_id, TODAY).await),
        "MEMBERSHIP_FINAL"
    );
    assert_eq!(
        code(extend_step(&f, id, step_id, TODAY, "причина").await),
        "MEMBERSHIP_FINAL"
    );
    assert_eq!(snapshot(&f, id).await, before);
}

#[tokio::test]
async fn extension_rejects_scheduled_and_current_freeze_and_requires_reason() {
    let f = MembershipFixture::new().await.unwrap();
    let id = issued(&f, f.client().await.unwrap()).await;
    let (_, step_id) = step(&f, id).await;
    freeze(&f, id, oct(17), oct(20), "пауза", TODAY)
        .await
        .unwrap();
    let before = snapshot(&f, id).await;

    for today in [TODAY, oct(17), oct(20)] {
        assert_eq!(
            code(extend_step(&f, id, step_id, today, "причина").await),
            "MEMBERSHIP_FROZEN"
        );
    }
    assert_eq!(
        code(extend_step(&f, id, step_id, oct(21), " \t\n ").await),
        "EXTENSION_REASON_REQUIRED"
    );
    let out_of_range = attempt!(f, tx => {
        by_id((&f.system).into(), &mut tx, id)
            .await?
            .extend_by_business_process(
                &f.system, &mut tx, step_id, PositiveInt::try_from(i32::MAX).unwrap(),
                "причина", oct(21),
            )
            .await
    });
    assert_eq!(code(out_of_range), "EXTENSION_DATE_OUT_OF_RANGE");
    assert_eq!(snapshot(&f, id).await, before);
}

#[tokio::test]
async fn extension_clears_expired_freeze_then_preserves_price_and_sessions() {
    let f = MembershipFixture::new().await.unwrap();
    let id = issued(&f, f.client().await.unwrap()).await;
    let (run_id, step_id) = step(&f, id).await;
    freeze(&f, id, oct(17), oct(20), "пауза", TODAY)
        .await
        .unwrap();
    f.set_remaining(id, 3).await.unwrap();
    let before = active(f.reload(id).await.unwrap());

    extend_step(&f, id, step_id, oct(21), "  причина  ")
        .await
        .unwrap();

    let after = active(f.reload(id).await.unwrap());
    assert!(after.freeze.is_none());
    assert_eq!(
        after.end_date,
        before.end_date.checked_add(7.days()).unwrap()
    );
    assert_eq!(after.terms.price, before.terms.price);
    assert_eq!(
        after.terms.sessions_remaining,
        before.terms.sessions_remaining
    );
    assert_eq!(after.terms.sessions_total, before.terms.sessions_total);
    assert_eq!(
        f.event_kinds(id).await.unwrap(),
        ["ISSUED", "ACTIVATED", "FROZEN", "UNFROZEN", "EXTENDED"]
    );
    assert_link(
        &f,
        id,
        "EXTENDED",
        run_id,
        step_id,
        json!({
            "previousEndDate": before.end_date.to_string(),
            "endDate": after.end_date.to_string(),
            "reason": "причина",
        }),
    )
    .await;
}

#[tokio::test]
async fn failed_step_audit_rolls_back_membership_history_and_expired_unfreeze() {
    let f = MembershipFixture::new().await.unwrap();
    let id = issued(&f, f.client().await.unwrap()).await;
    let (_, step_id) = step(&f, id).await;
    freeze(&f, id, oct(17), oct(20), "пауза", TODAY)
        .await
        .unwrap();
    sqlx::query(
        "ALTER TABLE audit_logs ADD CONSTRAINT reject_process_audit
         CHECK (NOT (data ? 'businessProcessStepId'))",
    )
    .execute(&f.db.pool)
    .await
    .unwrap();
    let before = snapshot(&f, id).await;

    let close_error = close_step(&f, id, step_id, oct(21)).await.unwrap_err();
    assert_eq!(snapshot(&f, id).await, before);
    let extend_error = extend_step(&f, id, step_id, oct(21), "причина")
        .await
        .unwrap_err();
    assert_eq!(snapshot(&f, id).await, before);
    for error in [close_error, extend_error] {
        assert!(matches!(
            error,
            AppError::ConstraintViolation { constraint: Some(name), .. }
                if name == "reject_process_audit"
        ));
    }
}
