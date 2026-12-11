//! Ограничения схемы бизнес-процессов в базе, созданной штатными миграциями.
#![allow(clippy::unwrap_used, reason = "вспомогательные функции DB-тестов")]

use athletica_core::ids::OrgId;
use athletica_core::testing::TestDb;
use domain::testing::{Issue, MembershipFixture};
use uuid::Uuid;

/// Связанные строки одной организации, включая закреплённый запуск и первую попытку.
#[derive(sqlx::FromRow)]
struct History {
    process: Uuid,
    version: Uuid,
    source_event: Uuid,
    run: Uuid,
    step: Uuid,
}

/// Пишет связанную историю [org] без доменных команд, чтобы проверить саму схему.
async fn history(db: &TestDb, org: OrgId) -> History {
    sqlx::query_as(
        "WITH process AS (
            INSERT INTO business_processes (org_id, event_type, name, draft_definition, draft_layout)
            VALUES ($1, 'MembershipExpired', 'Истечение', '{}', '{}') RETURNING id, event_type
         ), start_node AS (
            SELECT gen_random_uuid() AS id
         ), version AS (
            INSERT INTO business_process_versions
                (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
            SELECT $1, process.id, process.event_type, 1, start_node.id,
                   jsonb_build_object('startNodeId', start_node.id), '{}', '2026-10-16 12:00+00'
            FROM process, start_node RETURNING id, process_id, event_type, start_node_id, published_at
         ), binding AS (
            INSERT INTO business_process_bindings (org_id, event_type, active_version_id)
            SELECT $1, event_type, id FROM version
         ), event AS (
            INSERT INTO domain_events (id, org_id, event_type, payload, created_at)
            SELECT gen_random_uuid(), $1, event_type, '{\"type\":\"MembershipExpired\"}', published_at
            FROM version RETURNING id, created_at
         ), run AS (
            INSERT INTO business_process_runs
                (org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
            SELECT $1, event.id, version.process_id, version.id, 'READY', version.start_node_id, event.created_at
            FROM event, version
            RETURNING id, current_node_id, created_at
         ), step AS (
            INSERT INTO business_process_steps (org_id, run_id, node_id, state, started_at)
            SELECT $1, id, current_node_id, 'PENDING', created_at FROM run RETURNING id, started_at
         ), attempt AS (
            INSERT INTO business_process_step_attempts (org_id, step_id, attempt_number, started_at)
            SELECT $1, id, 1, started_at FROM step
         )
         SELECT process.id AS process, version.id AS version, event.id AS source_event,
                run.id AS run, step.id AS step FROM process, version, event, run, step",
    )
    .bind(org)
    .fetch_one(&db.pool)
    .await
    .unwrap()
}

/// Проверяет код PostgreSQL и имя конкретного ограничения, отвергшего запрос [sql].
async fn rejects(db: &TestDb, sql: &str, ids: &[Uuid], code: &str, constraint: &str) {
    let mut query = sqlx::query(sql);
    for id in ids {
        query = query.bind(id);
    }
    let Err(error) = query.execute(&db.pool).await else {
        panic!("{sql}: ожидалось нарушение ограничения {constraint}");
    };
    let error = error.as_database_error().unwrap();
    assert_eq!(error.code().as_deref(), Some(code), "{sql}: {error}");
    assert_eq!(error.constraint(), Some(constraint), "{sql}: {error}");
}

#[tokio::test]
async fn process_history_links_require_the_same_organization() {
    let f = MembershipFixture::new().await.unwrap();
    let db = &f.db;
    let other = db.ctx().await.unwrap();
    db.insert_employee(&other).await.unwrap();
    let own = history(db, f.ctx.org_id).await;
    let foreign = history(db, other.org_id).await;
    let email_id: Uuid = sqlx::query_scalar(
        "INSERT INTO org_emails (org_id, to_addresses, subject, text_body, html_body)
         VALUES ($1, ARRAY['admin@example.test'], 'Тема', 'Текст', 'Текст') RETURNING id",
    )
    .bind(other.org_id)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    let client = f.client().await.unwrap();
    let membership = f.issue(client, Issue::default()).await.unwrap();
    let membership_id = membership.terms().id;

    for (sql, ids, constraint) in [
        (
            "UPDATE business_processes SET created_by = $1 WHERE id = $2",
            [other.employee.id.0, own.process],
            "fk_bp_processes_author",
        ),
        (
            "INSERT INTO business_process_versions
                 (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
             SELECT org_id, $1, event_type, 2, start_node_id, definition, layout, published_at
             FROM business_process_versions WHERE id = $2",
            [foreign.process, own.version],
            "fk_bp_versions_process",
        ),
        (
            "INSERT INTO business_process_versions
                 (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at, published_by)
             SELECT org_id, process_id, event_type, 2, start_node_id, definition, layout, published_at, $1
             FROM business_process_versions WHERE id = $2",
            [other.employee.id.0, own.version],
            "fk_bp_versions_author",
        ),
        (
            "UPDATE business_process_bindings SET active_version_id = $1 WHERE active_version_id = $2",
            [foreign.version, own.version],
            "fk_bp_bindings_version",
        ),
        (
            "UPDATE business_process_runs SET source_event_id = $1 WHERE id = $2",
            [foreign.source_event, own.run],
            "fk_bp_runs_source_event",
        ),
        (
            "UPDATE business_process_steps SET run_id = $1 WHERE id = $2",
            [foreign.run, own.step],
            "fk_bp_steps_run",
        ),
        (
            "UPDATE business_process_steps SET email_id = $1 WHERE id = $2",
            [email_id, own.step],
            "fk_bp_steps_email",
        ),
        (
            "UPDATE business_process_step_attempts SET step_id = $1 WHERE step_id = $2",
            [foreign.step, own.step],
            "fk_bp_step_attempts_step",
        ),
        (
            "UPDATE membership_events SET business_process_step_id = $1 WHERE membership_id = $2",
            [foreign.step, membership_id.0],
            "fk_membership_events_bp_step",
        ),
    ] {
        rejects(db, sql, &ids, "23503", constraint).await;
    }
    rejects(
        db,
        "UPDATE business_process_runs SET process_id = $1, version_id = $2 WHERE id = $3",
        &[foreign.process, foreign.version, own.run],
        "23503",
        "fk_bp_runs_version",
    )
    .await;
    rejects(
        db,
        "UPDATE membership_events SET org_id = $1, business_process_step_id = $2 WHERE membership_id = $3",
        &[other.org_id.0, foreign.step, membership_id.0],
        "23503",
        "membership_events_membership_id_fkey",
    )
    .await;
    let linked = sqlx::query(
        "UPDATE membership_events SET business_process_step_id = $1
         WHERE membership_id = $2 AND business_process_step_id IS NULL",
    )
    .bind(own.step)
    .bind(membership_id)
    .execute(&db.pool)
    .await
    .unwrap();
    assert!(linked.rows_affected() > 0);
    rejects(
        db,
        "UPDATE business_process_bindings SET event_type = 'AnotherEvent' WHERE active_version_id = $1",
        &[own.version],
        "23503",
        "fk_bp_bindings_version",
    )
    .await;
    rejects(
        db,
        "UPDATE business_process_steps SET state = 'WAITING_EMAIL' WHERE id = $1",
        &[own.step],
        "23514",
        "chk_bp_steps_waiting_email",
    )
    .await;
}

#[tokio::test]
async fn run_process_must_own_the_pinned_version() {
    let db = TestDb::new().await.unwrap();
    let own = history(&db, db.ctx().await.unwrap().org_id).await;
    let other_process: Uuid = sqlx::query_scalar(
        "INSERT INTO business_processes (org_id, event_type, name, draft_definition, draft_layout)
         SELECT org_id, event_type, 'Другой процесс', draft_definition, draft_layout
         FROM business_processes WHERE id = $1 RETURNING id",
    )
    .bind(own.process)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    rejects(
        &db,
        "UPDATE business_process_runs SET process_id = $1 WHERE id = $2",
        &[other_process, own.run],
        "23503",
        "fk_bp_runs_version",
    )
    .await;
}

#[tokio::test]
async fn version_run_node_and_attempt_cannot_be_duplicated() {
    let db = TestDb::new().await.unwrap();
    let own = history(&db, db.ctx().await.unwrap().org_id).await;

    for (sql, id, constraint) in [
        (
            "INSERT INTO business_process_versions
                 (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
             SELECT org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at
             FROM business_process_versions WHERE id = $1",
            own.version,
            "uq_bp_versions_number",
        ),
        (
            "INSERT INTO business_process_runs
                 (org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
             SELECT org_id, source_event_id, process_id, version_id, state, current_node_id, created_at
             FROM business_process_runs WHERE id = $1",
            own.run,
            "uq_bp_runs_source_event",
        ),
        (
            "INSERT INTO business_process_steps (org_id, run_id, node_id, state, started_at)
             SELECT org_id, run_id, node_id, state, started_at FROM business_process_steps WHERE id = $1",
            own.step,
            "uq_bp_steps_run_node",
        ),
        (
            "INSERT INTO business_process_step_attempts (org_id, step_id, attempt_number, started_at)
             SELECT org_id, step_id, attempt_number, started_at FROM business_process_step_attempts WHERE step_id = $1",
            own.step,
            "business_process_step_attempts_pkey",
        ),
    ] {
        rejects(&db, sql, &[id], "23505", constraint).await;
    }
}

#[tokio::test]
async fn published_schema_is_immutable_and_run_retains_its_sources() {
    let db = TestDb::new().await.unwrap();
    let own = history(&db, db.ctx().await.unwrap().org_id).await;

    for sql in [
        "UPDATE business_process_versions SET definition = definition || '{\"nodes\":[]}' WHERE id = $1",
        "UPDATE business_process_versions SET layout = '{\"positions\":{}}' WHERE id = $1",
        "UPDATE business_process_versions SET start_node_id = gen_random_uuid() WHERE id = $1",
    ] {
        rejects(
            &db,
            sql,
            &[own.version],
            "23514",
            "chk_bp_versions_immutable",
        )
        .await;
    }
    for sql in [
        "INSERT INTO business_process_versions
             (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
         SELECT org_id, process_id, event_type, 2, gen_random_uuid(), definition, layout, published_at
         FROM business_process_versions WHERE id = $1",
        "INSERT INTO business_process_versions
             (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
         SELECT org_id, process_id, event_type, 2, start_node_id, definition - 'startNodeId', layout, published_at
         FROM business_process_versions WHERE id = $1",
    ] {
        rejects(&db, sql, &[own.version], "23514", "chk_bp_versions_start_node").await;
    }
    sqlx::query("UPDATE business_process_bindings SET active_version_id = NULL WHERE active_version_id = $1")
        .bind(own.version)
        .execute(&db.pool)
        .await
        .unwrap();
    rejects(
        &db,
        "DELETE FROM business_process_versions WHERE id = $1",
        &[own.version],
        "23503",
        "fk_bp_runs_version",
    )
    .await;
    rejects(
        &db,
        "DELETE FROM domain_events WHERE id = $1",
        &[own.source_event],
        "23503",
        "fk_bp_runs_source_event",
    )
    .await;
}
