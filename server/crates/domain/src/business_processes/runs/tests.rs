use std::time::Duration;

use athletica_core::ids::{
    BusinessProcessFailureId, BusinessProcessId, BusinessProcessVersionId, ClientId, EmployeeId,
};
use jiff::civil::{Date, date};
use tokio::time::timeout;
use uuid::Uuid;

use crate::testing::{Issue, MembershipFixture};

use super::*;

mod email;
mod manual_retry;
mod retries;

struct RunFixture {
    membership: MembershipFixture,
    client_id: ClientId,
    membership_id: MembershipId,
    end_date: Date,
    run_id: BusinessProcessRunId,
    start_node_id: BusinessProcessNodeId,
    nodes: [BusinessProcessNodeId; 5],
    now: Timestamp,
}

impl RunFixture {
    async fn new() -> anyhow::Result<Self> {
        Self::with_graph(|start, [extend, task, notification, close, end]| {
            let text = |text: &str| json!([{ "type": "text", "text": text }]);
            // Фикстура ставит указатель на первый проверяемый предметный узел.
            (
                extend,
                json!([
                    { "type": "start", "id": start, "next": extend },
                    { "type": "membership_extend", "id": extend, "next": task, "days": 7,
                      "reason": text("Продление") },
                    { "type": "task_create", "id": task, "next": notification,
                      "title": text("Проверить абонемент"), "description": [], "assignee": { "type": "unassigned" } },
                    { "type": "notification_send", "id": notification, "next": close, "recipient": { "type": "issuer" },
                      "title": text("Абонемент продлён"), "text": text("Проверьте срок") },
                    { "type": "membership_close", "id": close, "next": end },
                    { "type": "end", "id": end }
                ]),
            )
        })
        .await
    }

    async fn with_graph(
        graph: impl FnOnce(
            BusinessProcessNodeId,
            [BusinessProcessNodeId; 5],
        ) -> (BusinessProcessNodeId, Value),
    ) -> anyhow::Result<Self> {
        let membership = MembershipFixture::new().await?;
        let org_id = membership.system.org_id;
        let client_id = membership.client().await?;
        let issued = membership.issue(client_id, Issue::default()).await?;
        let membership_id = issued.terms().id;
        let crate::memberships::Membership::Active(active) = issued else {
            anyhow::bail!("тестовый абонемент должен быть активным");
        };
        let end_date = active.end_date;
        let now = MembershipFixture::noon(date(2026, 11, 20))?;
        let nodes = std::array::from_fn(|_| BusinessProcessNodeId::generate());
        let start = BusinessProcessNodeId::generate();
        let (current_node, graph_nodes) = graph(start, nodes);
        let process_id = BusinessProcessId::generate();
        let version_id = BusinessProcessVersionId::generate();
        let event_id = Uuid::now_v7();
        let run_id = BusinessProcessRunId::generate();
        let definition = json!({
            "schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start,
            "nodes": graph_nodes
        });
        let mut tx = membership.db.pool.begin().await?;
        sqlx::query(
            "INSERT INTO business_processes (id, org_id, event_type, name, draft_definition, draft_layout)
             VALUES ($1, $2, 'MembershipExpired', 'Тест', '{}', '{}')",
        )
        .bind(process_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO business_process_versions
                (id, org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
             VALUES ($1, $2, $3, 'MembershipExpired', 1, $4, $5, '{}', $6)",
        )
        .bind(version_id)
        .bind(org_id)
        .bind(process_id)
        .bind(start)
        .bind(definition)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO domain_events (id, org_id, event_type, payload)
             VALUES ($1, $2, 'MembershipExpired', $3)",
        )
        .bind(event_id)
        .bind(org_id)
        .bind(json!({ "type": "MembershipExpired", "membershipId": membership_id }))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO business_process_runs
                (id, org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
             SELECT $1, v.org_id, $2, v.process_id, v.id, 'READY', $5, $4
             FROM business_process_versions v WHERE v.id = $3",
        )
        .bind(run_id)
        .bind(event_id)
        .bind(version_id)
        .bind(now.to_sqlx())
        .bind(current_node)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Self {
            membership,
            client_id,
            membership_id,
            end_date,
            run_id,
            start_node_id: start,
            nodes,
            now,
        })
    }

    fn pool(&self) -> &PgPool {
        &self.membership.db.pool
    }

    /// Делает технический повтор доступным сразу, чтобы тесту не ждать по таймеру.
    async fn make_retry_due(&self) -> anyhow::Result<()> {
        sqlx::query("UPDATE business_process_runs SET next_attempt_at = DEFAULT WHERE id = $1")
            .bind(self.run_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    async fn close_manually(&self) -> anyhow::Result<()> {
        let actor = Actor::Employee(&self.membership.ctx);
        let mut tx = self.pool().begin().await?;
        let today = org::today_of(actor, &mut tx, self.now).await?;
        crate::memberships::by_id(actor, &mut tx, self.membership_id)
            .await?
            .close_manually(actor, &mut tx, today)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn branch_result(&self) -> anyhow::Result<(i32, Value)> {
        Ok(sqlx::query_as(
            "SELECT attempt_count, result FROM business_process_steps
             WHERE run_id = $1 AND node_id = $2 AND state = 'SUCCEEDED'",
        )
        .bind(self.run_id)
        .bind(self.nodes[0])
        .fetch_one(self.pool())
        .await?)
    }

    async fn assert_progress(&self, completed: usize) -> anyhow::Result<()> {
        let (current_node_id, state, started_at): (
            Option<BusinessProcessNodeId>,
            String,
            Option<jiff_sqlx::Timestamp>,
        ) = sqlx::query_as(
            "SELECT current_node_id, state, started_at FROM business_process_runs WHERE id = $1",
        )
        .bind(self.run_id)
        .fetch_one(self.pool())
        .await?;
        assert_eq!(current_node_id, Some(self.nodes[completed]));
        assert_eq!(state, "READY");
        assert_eq!(
            started_at.map(|time| time.to_jiff()),
            (completed > 0).then_some(self.now)
        );

        let steps: Vec<(BusinessProcessNodeId, String, i32, Value, i32, String, Value)> =
            sqlx::query_as(
                "SELECT s.node_id, s.state, s.attempt_count, s.result, a.attempt_number, a.outcome, a.input_values
                 FROM business_process_steps s LEFT JOIN business_process_step_attempts a
                   ON (a.org_id, a.step_id) = (s.org_id, s.id)
                 WHERE s.run_id = $1",
            )
            .bind(self.run_id)
            .fetch_all(self.pool())
            .await?;
        assert_eq!(steps.len(), completed);
        for (node_id, state, count, result, number, outcome, input) in &steps {
            assert!(self.nodes[..completed].contains(node_id));
            assert_eq!(state, "SUCCEEDED");
            assert_eq!(outcome, "SUCCEEDED");
            assert_eq!((*count, *number), (1, 1));
            assert!(result.is_object() && input.is_object());
        }

        let (end_date, close_reason): (jiff_sqlx::Date, Option<String>) =
            sqlx::query_as("SELECT end_date, close_reason FROM memberships WHERE id = $1")
                .bind(self.membership_id)
                .fetch_one(self.pool())
                .await?;
        let expected_end = self
            .end_date
            .checked_add(jiff::Span::new().days(if completed > 0 { 7 } else { 0 }))?;
        assert_eq!(end_date.to_jiff(), expected_end);
        assert_eq!(
            close_reason.as_deref(),
            (completed >= 4).then_some("BUSINESS_PROCESS")
        );
        let history: Vec<(BusinessProcessNodeId, String)> = sqlx::query_as(
            "SELECT s.node_id, e.kind FROM membership_events e
             JOIN business_process_steps s ON (s.org_id, s.id) = (e.org_id, e.business_process_step_id)
             WHERE e.membership_id = $1 ORDER BY e.kind DESC",
        )
        .bind(self.membership_id)
        .fetch_all(self.pool())
        .await?;
        let expected_history = [
            (self.nodes[0], "EXTENDED".to_owned()),
            (self.nodes[3], "CLOSED".to_owned()),
        ];
        assert_eq!(
            history,
            expected_history[..usize::from(completed >= 1) + usize::from(completed >= 4)]
        );

        let tasks: Vec<TaskId> = sqlx::query_scalar("SELECT id FROM tasks WHERE client_id = $1")
            .bind(self.client_id)
            .fetch_all(self.pool())
            .await?;
        let notifications: Vec<(Uuid, EmployeeId)> = sqlx::query_as(
            "SELECT n.id, r.employee_id FROM notifications n
             JOIN notification_recipients r ON r.notification_id = n.id
             WHERE n.org_id = $1 AND n.content->>'kind' = 'business_process_message'",
        )
        .bind(self.membership.system.org_id)
        .fetch_all(self.pool())
        .await?;
        assert_eq!(tasks.len(), usize::from(completed >= 2));
        assert_eq!(notifications.len(), usize::from(completed >= 3));
        for (node_id, _, _, result, _, _, _) in steps {
            if node_id == self.nodes[1] {
                assert_eq!(result, json!({ "taskId": tasks[0] }));
            }
            if node_id == self.nodes[2] {
                assert_eq!(result, json!({ "notificationId": notifications[0].0 }));
                assert_eq!(notifications[0].1, self.membership.ctx.employee.id);
            }
        }
        Ok(())
    }
}

#[tokio::test]
async fn second_worker_skips_the_locked_run() -> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    fixture.assert_progress(0).await?;
    let mut first_worker = fixture.pool().begin().await?;
    for completed in 1..fixture.nodes.len() {
        assert!(execute_one(&mut first_worker, fixture.now).await?);
        let second =
            timeout(Duration::from_secs(5), run_one(fixture.pool(), fixture.now)).await??;
        assert!(!second);
        fixture.assert_progress(completed - 1).await?;
        first_worker.commit().await?;
        fixture.assert_progress(completed).await?;
        first_worker = fixture.pool().begin().await?;
    }
    Ok(())
}

#[tokio::test]
async fn connection_loss_before_commit_rolls_back_effect_and_progress() -> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    for completed in 1..fixture.nodes.len() {
        let mut worker = fixture.pool().begin().await?;
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *worker)
            .await?;
        assert!(execute_one(&mut worker, fixture.now).await?);
        let disconnected: bool = sqlx::query_scalar("SELECT pg_terminate_backend($1, 5000)")
            .bind(pid)
            .fetch_one(fixture.pool())
            .await?;
        assert!(disconnected);
        assert!(worker.commit().await.is_err());
        fixture.assert_progress(completed - 1).await?;
        assert!(run_one(fixture.pool(), fixture.now).await?);
        fixture.assert_progress(completed).await?;
    }
    Ok(())
}

#[tokio::test]
async fn lost_commit_acknowledgement_resumes_at_the_next_node() -> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    for completed in 1..fixture.nodes.len() {
        // Запись уже зафиксирована, восстанавливающийся воркер знает только состояние очереди.
        let _lost_acknowledgement = run_one(fixture.pool(), fixture.now).await;
        fixture.assert_progress(completed).await?;
    }
    Ok(())
}

fn conditional_graph(
    start: BusinessProcessNodeId,
    [gate, extend, end, ..]: [BusinessProcessNodeId; 5],
) -> (BusinessProcessNodeId, Value) {
    let state_is = |state: &str| {
        json!({
            "type": "compare",
            "comparison": {
                "field": "membership_state", "operator": "eq",
                "value": { "type": "membership_state", "value": state }
            }
        })
    };
    (
        start,
        json!([
            { "type": "start", "id": start, "next": gate },
            { "type": "condition", "id": gate, "onTrue": extend, "onFalse": end,
              "condition": { "type": "all", "conditions": [
                  state_is("ACTIVE"),
                  { "type": "any", "conditions": [state_is("REVOKED"), state_is("ACTIVE")] }
              ] }
            },
            { "type": "membership_extend", "id": extend, "next": end, "days": 7,
              "reason": [{ "type": "text", "text": "Продление" }] },
            { "type": "end", "id": end }
        ]),
    )
}

#[tokio::test]
async fn start_gate_and_end_record_the_path_using_current_data() -> anyhow::Result<()> {
    let fixture = RunFixture::with_graph(conditional_graph).await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    fixture.close_manually().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let [gate, _, end, ..] = fixture.nodes;
    assert_eq!(
        fixture.branch_result().await?,
        (1, json!({ "matched": false, "nextNodeId": end }))
    );
    let finish = fixture.now.checked_add(jiff::Span::new().seconds(1))?;
    assert!(run_one(fixture.pool(), finish).await?);
    assert!(!run_one(fixture.pool(), finish).await?);
    let (state, node, started, finished): (
        String,
        Option<BusinessProcessNodeId>,
        jiff_sqlx::Timestamp,
        jiff_sqlx::Timestamp,
    ) = sqlx::query_as(
        "SELECT state, current_node_id, started_at, finished_at FROM business_process_runs WHERE id = $1",
    )
    .bind(fixture.run_id)
    .fetch_one(fixture.pool())
    .await?;
    assert_eq!((state.as_str(), node), ("SUCCEEDED", None));
    assert_eq!(
        (started.to_jiff(), finished.to_jiff()),
        (fixture.now, finish)
    );
    let path: Vec<BusinessProcessNodeId> = sqlx::query_scalar(
        "SELECT s.node_id FROM business_process_steps s
         JOIN business_process_runs r ON r.id = s.run_id
         JOIN business_process_versions v ON v.id = r.version_id
         JOIN business_process_step_attempts a ON (a.org_id, a.step_id) = (s.org_id, s.id)
         WHERE r.id = $1 AND s.state = 'SUCCEEDED' AND a.outcome = 'SUCCEEDED'
         ORDER BY CASE WHEN s.node_id = v.start_node_id THEN 0 ELSE 1 END, s.finished_at",
    )
    .bind(fixture.run_id)
    .fetch_all(fixture.pool())
    .await?;
    assert_eq!(path, [fixture.start_node_id, gate, end]);
    Ok(())
}

#[tokio::test]
async fn retry_checks_the_action_again_and_preserves_the_successful_gate() -> anyhow::Result<()> {
    let fixture = RunFixture::with_graph(conditional_graph).await?;
    let [_, extend, ..] = fixture.nodes;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let branch = (1, json!({ "matched": true, "nextNodeId": extend }));
    assert_eq!(fixture.branch_result().await?, branch);

    fixture.close_manually().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let (_, failure_id) = manual_retry::current_failure(&fixture).await?;
    let mut tx = fixture.pool().begin().await?;
    retry_run(
        &fixture.membership.ctx,
        &mut tx,
        fixture.run_id,
        failure_id,
        fixture.now,
    )
    .await?;
    tx.commit().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    assert_eq!(fixture.branch_result().await?, branch);

    let attempts: Vec<(i32, String)> = sqlx::query_as(
        "SELECT a.attempt_number, a.error_code FROM business_process_step_attempts a
         JOIN business_process_steps s ON (s.org_id, s.id) = (a.org_id, a.step_id)
         WHERE s.run_id = $1 AND s.node_id = $2 AND s.state = 'FAILED' AND a.outcome = 'FAILED'
         ORDER BY a.attempt_number",
    )
    .bind(fixture.run_id)
    .bind(extend)
    .fetch_all(fixture.pool())
    .await?;
    assert_eq!(
        attempts,
        [
            (1, "MEMBERSHIP_FINAL".into()),
            (2, "MEMBERSHIP_FINAL".into())
        ]
    );
    let end_date: jiff_sqlx::Date =
        sqlx::query_scalar("SELECT end_date FROM memberships WHERE id = $1")
            .bind(fixture.membership_id)
            .fetch_one(fixture.pool())
            .await?;
    assert_eq!(end_date.to_jiff(), fixture.end_date);
    assert!(!run_one(fixture.pool(), fixture.now).await?);
    Ok(())
}

#[tokio::test]
async fn unsupported_first_node_is_saved_in_the_existing_run_history() -> anyhow::Result<()> {
    let fixture =
        RunFixture::with_graph(|start, _| (start, json!([{ "type": "unknown", "id": start }])))
            .await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    assert!(!run_one(fixture.pool(), fixture.now).await?);
    let (attempt, code, message): (i32, String, String) = sqlx::query_as(
        "SELECT a.attempt_number, a.error_code, a.error_message
         FROM business_process_runs r
         JOIN business_process_versions v ON (v.org_id, v.id) = (r.org_id, r.version_id)
         JOIN business_process_steps s ON (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
         JOIN business_process_step_attempts a ON (a.org_id, a.step_id) = (s.org_id, s.id)
         WHERE r.id = $1 AND r.state = 'FAILED' AND r.finished_at = $2 AND r.started_at = $2
           AND r.current_node_id = v.start_node_id AND s.state = 'FAILED' AND a.outcome = 'FAILED'",
    )
    .bind(fixture.run_id)
    .bind(fixture.now.to_sqlx())
    .fetch_one(fixture.pool())
    .await?;
    assert_eq!((attempt, code.as_str()), (1, "BUSINESS_PROCESS_DEFINITION"));
    assert!(!message.is_empty());
    Ok(())
}
