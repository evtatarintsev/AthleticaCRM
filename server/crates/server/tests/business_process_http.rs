//! HTTP и проекции бизнес-процессов с настоящими сессиями и PostgreSQL.

use std::sync::Arc;

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::ids::{
    BusinessProcessNodeId, BusinessProcessRunId, BusinessProcessStepId, ClientId, MembershipId,
    UserId,
};
use athletica_core::testing::employee_ctx;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use domain::auth::{AuthUser, sessions};
use domain::business_processes::nodes::DraftNode;
use domain::business_processes::publication;
use domain::business_processes::runs::run_one;
use domain::business_processes::templates::{Template, install_template};
use domain::events::{self, DomainEvent};
use domain::testing::{Issue, MembershipFixture};
use jiff::Timestamp;
use jiff::civil::date;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use server::config::Config;
use server::state::AppState;
use tower::ServiceExt;

const NOW: Timestamp = Timestamp::constant(1_790_000_000, 0);

struct Fixture {
    membership: MembershipFixture,
    state: Arc<AppState>,
    app: Router,
    owner_token: String,
}

impl Fixture {
    async fn new() -> anyhow::Result<Self> {
        let membership = MembershipFixture::new().await?;
        let state = Arc::new(AppState::new(
            &Config::from_lookup(|_| None)?,
            membership.db.pool.clone(),
        )?);
        let owner_token = access_token(&state, &membership.ctx).await?;
        let app = server::app(state.clone());
        Ok(Self {
            membership,
            state,
            app,
            owner_token,
        })
    }

    async fn ok(&self, path: &str, body: Option<Value>) -> anyhow::Result<Value> {
        let (status, response) = send(&self.app, &self.owner_token, path, body).await?;
        assert_eq!(status, StatusCode::OK, "{path}: {response}");
        Ok(response)
    }

    async fn issue(&self) -> anyhow::Result<(ClientId, MembershipId)> {
        let client = self.membership.client().await?;
        let membership = self.membership.issue(client, Issue::default()).await?;
        Ok((client, membership.terms().id))
    }

    async fn publish_expiration(
        &self,
        membership_id: MembershipId,
    ) -> anyhow::Result<BusinessProcessRunId> {
        let mut tx = self.state.db.begin().await?;
        events::publish(
            Actor::System(&self.membership.system),
            &mut tx,
            &DomainEvent::MembershipExpired { membership_id },
            NOW,
        )
        .await?;
        let run = sqlx::query_scalar(
            "SELECT r.id FROM business_process_runs r
             JOIN domain_events e ON (e.org_id, e.id) = (r.org_id, r.source_event_id)
             WHERE r.org_id = $1 AND e.payload->>'membershipId' = $2",
        )
        .bind(self.membership.ctx.org_id)
        .bind(membership_id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(run)
    }
}

async fn access_token(state: &AppState, ctx: &EmployeeCtx) -> anyhow::Result<String> {
    let now = state.clock.now();
    let session = sessions::open(
        &mut *state.db.acquire().await?,
        ctx.user_id,
        ctx.org_id,
        None,
        None,
        now,
        now,
    )
    .await?;
    let user = AuthUser {
        id: ctx.user_id,
        org_id: ctx.org_id,
        branch_id: ctx.branch_id,
        employee_id: ctx.employee.id,
        username: ctx.user_id.to_string(),
    };
    let expires_at = now.checked_add(jiff::SignedDuration::from_hours(1))?;
    Ok(state.jwt.access_token(&user, session.id, expires_at))
}

async fn send(
    app: &Router,
    token: &str,
    path: &str,
    body: Option<Value>,
) -> anyhow::Result<(StatusCode, Value)> {
    let path = format!("/api/business-processes/{path}");
    send_at(app, token, &path, body).await
}

async fn send_at(
    app: &Router,
    token: &str,
    path: &str,
    body: Option<Value>,
) -> anyhow::Result<(StatusCode, Value)> {
    let (request, body) = match body {
        Some(body) => (
            Request::post(path).header("content-type", "application/json"),
            Body::from(body.to_string()),
        ),
        None => (Request::get(path), Body::empty()),
    };
    let request = request
        .header("authorization", format!("Bearer {token}"))
        .body(body)?;
    let response = app.clone().oneshot(request).await?;
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 256 * 1024).await?;
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((parts.status, value))
}

#[tokio::test]
async fn membership_history_exposes_exact_step_only_with_current_org_permission()
-> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    let owner = &fixture.membership.ctx;
    let employee = EmployeeCtx {
        branch_id: owner.branch_id,
        ..employee_ctx(owner.org_id)
    };
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
        .bind(employee.user_id)
        .bind(employee.user_id.to_string())
        .execute(pool)
        .await?;
    fixture.membership.db.insert_employee(&employee).await?;
    let token = access_token(&fixture.state, &employee).await?;

    let now = MembershipFixture::noon(date(2026, 11, 17))?;
    let mut revision = 0;
    let mut effects = Vec::new();
    for template in [Template::CloseExpired, Template::ExtendAndNotify] {
        let (_, membership_id) = fixture.issue().await?;
        let mut tx = pool.begin().await?;
        let draft = install_template(Actor::Employee(owner), &mut tx, template, owner.lang).await?;
        revision = publication::publish(owner, &mut tx, draft.id, draft.revision, revision, now)
            .await?
            .binding_revision;
        tx.commit().await?;
        let run_id = fixture.publish_expiration(membership_id).await?;
        while run_one(pool, now).await? {}

        let node_id = draft
            .definition
            .nodes
            .iter()
            .find_map(|node| match node {
                DraftNode::MembershipClose { id, .. } | DraftNode::MembershipExtend { id, .. } => {
                    Some(*id)
                }
                _ => None,
            })
            .expect("предметный узел БП");
        let step_id: BusinessProcessStepId = sqlx::query_scalar(
            "SELECT id FROM business_process_steps
             WHERE org_id = $1 AND run_id = $2 AND node_id = $3 AND state = 'SUCCEEDED'",
        )
        .bind(owner.org_id)
        .bind(run_id)
        .bind(node_id)
        .fetch_one(pool)
        .await?;
        let event = match template {
            Template::CloseExpired => json!({
                "type": "closed", "reason": "BUSINESS_PROCESS", "closedOn": "2026-11-17"
            }),
            Template::ExtendAndNotify => json!({
                "type": "extended", "previousEndDate": "2026-11-15", "endDate": "2026-11-22",
                "reason": i18n::business_processes::TEMPLATE_EXTEND_REASON.get(owner.lang)
            }),
            Template::ReviewRemaining => unreachable!(),
        };
        effects.push((
            membership_id,
            event,
            json!({"runId": run_id, "stepId": step_id}),
        ));
    }

    let (_, manual_id) = fixture.issue().await?;
    let (status, response) = send_at(
        &fixture.app,
        &fixture.owner_token,
        "/api/memberships/close",
        Some(json!({"membershipId": manual_id})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{response}");

    let history = async |token: &str, membership_id| {
        send_at(
            &fixture.app,
            token,
            "/api/memberships/history",
            Some(json!({"membershipId": membership_id})),
        )
        .await
    };
    let mut original = Vec::new();
    for granted in [None, Some(true), Some(false)] {
        if let Some(granted) = granted {
            sqlx::query(
                "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
                 VALUES ($1, 'CAN_MANAGE_BUSINESS_PROCESSES', $2)
                 ON CONFLICT (employee_id, permission_key) DO UPDATE SET is_granted = EXCLUDED.is_granted",
            )
            .bind(employee.employee.id)
            .bind(granted)
            .execute(pool)
            .await?;
        }
        for (index, (id, event, link)) in effects.iter().enumerate() {
            let (status, mut response) = history(&token, *id).await?;
            assert_eq!(status, StatusCode::OK, "{response}");
            let entries = response["entries"].as_array_mut().expect("история");
            let action = entries
                .iter_mut()
                .find(|entry| entry["event"] == *event)
                .expect("предметное действие БП");
            assert_eq!(action["actorId"], Value::Null);
            assert_eq!(action["actorName"], Value::Null);
            let expected_link = if granted == Some(true) {
                link
            } else {
                &Value::Null
            };
            assert_eq!(action.get("businessProcess"), Some(expected_link));
            action["businessProcess"] = Value::Null;
            assert!(
                entries
                    .iter()
                    .all(|entry| entry["businessProcess"].is_null())
            );
            if granted.is_none() {
                original.push(response);
            } else {
                assert_eq!(response, original[index]);
            }
        }
    }

    let (status, manual) = history(&fixture.owner_token, manual_id).await?;
    assert_eq!(status, StatusCode::OK, "{manual}");
    let action = &manual["entries"][0];
    assert_eq!(action["event"]["type"], "closed");
    assert_eq!(action["event"]["reason"], "MANUAL");
    assert_eq!(action["actorId"], json!(owner.employee.id));
    assert_eq!(action.get("businessProcess"), Some(&Value::Null));

    let (outsider, _) = fixture.membership.other_org().await?;
    let foreign = access_token(&fixture.state, &outsider).await?;
    let (status, response) = history(&foreign, effects[0].0).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{response}");
    assert_eq!(response["code"], "MEMBERSHIP_NOT_FOUND");
    Ok(())
}

async fn error(
    app: &Router,
    token: &str,
    path: &str,
    body: Option<Value>,
    code: &str,
) -> anyhow::Result<()> {
    let (status, response) = send(app, token, path, body).await?;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {response}");
    assert_eq!(response["code"], code, "{path}: {response}");
    Ok(())
}

#[tokio::test]
async fn management_requires_current_org_permission_and_prepares_paged_history()
-> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    let owner = &fixture.membership.ctx;
    let employee = EmployeeCtx {
        user_id: UserId::generate(),
        branch_id: owner.branch_id,
        ..employee_ctx(owner.org_id)
    };
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
        .bind(employee.user_id)
        .bind(employee.user_id.to_string())
        .execute(pool)
        .await?;
    fixture.membership.db.insert_employee(&employee).await?;
    let (outsider, _) = fixture.membership.other_org().await?;
    let manager = access_token(&fixture.state, &employee).await?;
    let foreign = access_token(&fixture.state, &outsider).await?;

    error(&fixture.app, &manager, "validate", Some(json!({
        "definition": {"schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": null, "nodes": []}
    })), "PERMISSION_DENIED").await?;

    let caps = fixture
        .ok("editor-capabilities?eventType=MembershipExpired", None)
        .await?;
    assert_eq!(caps["selectedEvent"]["nodeTypes"][0], "start");
    assert_eq!(
        fixture.ok("catalog", None).await?["templates"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    let draft = fixture
        .ok(
            "install-template",
            Some(json!({"templateKey": "review_remaining"})),
        )
        .await?;
    let process = draft["id"].as_str().expect("id процесса");
    let process_path = format!("detail?id={process}");
    let detail = fixture.ok(&process_path, None).await?;
    assert_eq!(detail["draft"], draft);
    assert_eq!(detail["bindingRevision"], 0);
    assert!(detail["latestVersion"].is_null());
    assert_eq!(detail["hasUnpublishedChanges"], true);

    let published = fixture.ok("publish", Some(json!({
        "id": process, "expectedDraftRevision": draft["draftRevision"], "expectedBindingRevision": 0
    }))).await?;
    let (_, member1) = fixture.issue().await?;
    let (client2, member2) = fixture.issue().await?;
    let run1 = fixture.publish_expiration(member1).await?;
    let run2 = fixture.publish_expiration(member2).await?;

    let other = fixture
        .ok(
            "install-template",
            Some(json!({"templateKey": "close_expired"})),
        )
        .await?;
    let other_id = other["id"].as_str().expect("id второго процесса");
    let swapped = fixture
        .ok(
            "publish",
            Some(json!({
                "id": other_id, "expectedDraftRevision": other["draftRevision"],
                "expectedBindingRevision": published["bindingRevision"]
            })),
        )
        .await?;
    let (_, member3) = fixture.issue().await?;
    let run3 = fixture.publish_expiration(member3).await?;

    let old = fixture.ok(&process_path, None).await?;
    assert_eq!(old["latestVersion"]["id"], published["versionId"]);
    assert_eq!(old["activeVersion"]["id"], swapped["versionId"]);
    assert_eq!(old["hasUnpublishedChanges"], false);
    fixture.ok("save-draft", Some(json!({
        "id": process, "expectedDraftRevision": old["draft"]["draftRevision"],
        "name": "Новое название", "definition": draft["definition"], "layout": draft["layout"]
    }))).await?;
    assert_eq!(
        fixture.ok(&process_path, None).await?["hasUnpublishedChanges"],
        true
    );

    let page = fixture.ok("list?pageSize=1", None).await?;
    assert_eq!(page["total"], 2);
    assert_eq!(page["items"][0]["id"], other_id);
    assert_eq!(page["items"][0]["isActive"], true);
    assert_eq!(page["items"][0]["hasUnpublishedChanges"], false);

    let run_path = format!("runs/detail?id={run2}");
    let run = fixture.ok(&run_path, None).await?;
    assert_eq!(run["run"]["state"], "READY");
    assert_eq!(
        run["run"]["source"],
        json!({
            "membershipId": member2, "membershipName": "8 занятий", "clientId": client2, "clientName": "Иван"
        })
    );
    assert_eq!(run["version"], old["latestVersion"]);
    assert_eq!(
        run["currentNodeId"],
        run["version"]["definition"]["startNodeId"]
    );
    assert!(run["nextAttemptAt"].is_string());
    assert_eq!(run["steps"], json!([]));
    let recent = fixture.ok("runs/list?pageSize=1", None).await?;
    assert_eq!(recent["total"], 3);
    assert_eq!(
        recent["items"][0]["id"],
        json!([run1, run2, run3].into_iter().max())
    );
    let mut ordered = [run1, run2];
    ordered.sort_unstable_by(|a, b| b.cmp(a));
    for (page_index, expected) in ordered.into_iter().enumerate() {
        let page = fixture
            .ok(
                &format!("runs/list?processId={process}&page={page_index}&pageSize=1"),
                None,
            )
            .await?;
        assert_eq!(page["total"], 2);
        assert_eq!(page["items"].as_array().map(Vec::len), Some(1));
        assert_eq!(page["items"][0]["id"], json!(expected));
    }
    let empty = fixture
        .ok(
            &format!("runs/list?processId={process}&page=2&pageSize=1"),
            None,
        )
        .await?;
    assert_eq!(empty, json!({"total": 2, "items": []}));

    error(&fixture.app, &manager, &run_path, None, "PERMISSION_DENIED").await?;
    for granted in [true, false] {
        sqlx::query(
            "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
             VALUES ($1, 'CAN_MANAGE_BUSINESS_PROCESSES', $2)
             ON CONFLICT (employee_id, permission_key) DO UPDATE SET is_granted = EXCLUDED.is_granted",
        )
        .bind(employee.employee.id)
        .bind(granted)
        .execute(pool)
        .await?;
        if granted {
            let (status, response) = send(&fixture.app, &manager, &run_path, None).await?;
            assert_eq!(status, StatusCode::OK, "{response}");
            assert_eq!(response, run);
        } else {
            error(&fixture.app, &manager, &run_path, None, "PERMISSION_DENIED").await?;
            error(&fixture.app, &manager, "catalog", None, "PERMISSION_DENIED").await?;
            error(
                &fixture.app,
                &manager,
                "disable",
                Some(json!({
                    "id": other_id, "expectedBindingRevision": swapped["bindingRevision"]
                })),
                "PERMISSION_DENIED",
            )
            .await?;
        }
    }

    error(
        &fixture.app,
        &foreign,
        &run_path,
        None,
        "BUSINESS_PROCESS_RUN_NOT_FOUND",
    )
    .await?;
    error(
        &fixture.app,
        &foreign,
        &process_path,
        None,
        "BUSINESS_PROCESS_NOT_FOUND",
    )
    .await?;
    let (status, foreign_page) = send(
        &fixture.app,
        &foreign,
        &format!("runs/list?processId={process}"),
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(foreign_page, json!({"total": 0, "items": []}));

    fixture
        .ok(
            "disable",
            Some(json!({
                "id": other_id, "expectedBindingRevision": swapped["bindingRevision"]
            })),
        )
        .await?;
    let inactive = fixture.ok(&process_path, None).await?;
    assert!(inactive["activeVersion"].is_null());
    assert_eq!(inactive["latestVersion"]["id"], published["versionId"]);
    Ok(())
}

#[tokio::test]
async fn retry_accepts_only_the_current_failure_and_email_wait_is_visible() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    let org = fixture.membership.ctx.org_id;
    let draft = fixture
        .ok(
            "create",
            Some(json!({"name": "Письмо", "eventType": "MembershipExpired"})),
        )
        .await?;
    let start = &draft["definition"]["startNodeId"];
    let gate = BusinessProcessNodeId::generate();
    let email = BusinessProcessNodeId::generate();
    let end = BusinessProcessNodeId::generate();
    let definition = json!({
        "schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start,
        "nodes": [
            {"type": "start", "id": start, "next": gate},
            {"type": "condition", "id": gate, "onTrue": email, "onFalse": end,
             "condition": {"type": "compare", "comparison": {
                "field": "remaining_sessions", "operator": "gt", "value": {"type": "number", "value": 0}
             }}},
            {"type": "email_send", "id": email, "next": end, "recipient": {"type": "client_primary_email"},
             "subject": [{"type": "text", "text": "CRM"}], "text": [{"type": "text", "text": "Проверка"}]},
            {"type": "end", "id": end}
        ]
    });
    let layout = json!({
        "positions": {start.as_str().expect("id узла"): {"x": 4.0, "y": 2.0}},
        "viewport": {"x": 10.0, "y": 20.0, "zoom": 1.0}
    });
    let (_, membership_id) = fixture.issue().await?;
    let preview = fixture.ok("preview", Some(json!({
        "definition": {"schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start,
            "nodes": [{"type": "start", "id": start, "next": end}, {"type": "end", "id": end}]},
        "membershipId": membership_id
    }))).await?;
    assert_eq!(
        preview["steps"][1],
        json!({"nodeId": end, "outcome": {"type": "end"}})
    );
    assert_eq!(fixture.ok("runs/list", None).await?["total"], 0);

    let saved = fixture.ok("save-draft", Some(json!({
        "id": draft["id"], "name": draft["name"], "expectedDraftRevision": draft["draftRevision"],
        "definition": definition, "layout": layout
    }))).await?;
    let published = fixture.ok("publish", Some(json!({
        "id": saved["id"], "expectedDraftRevision": saved["draftRevision"], "expectedBindingRevision": 0
    }))).await?;
    let run = fixture.publish_expiration(membership_id).await?;
    let path = format!("runs/detail?id={run}");
    for _ in 0..3 {
        assert!(run_one(pool, NOW).await?);
    }
    let failed = fixture.ok(&path, None).await?;
    assert_eq!(failed["run"]["state"], "FAILED");
    assert_eq!(failed["steps"].as_array().map(Vec::len), Some(3));
    assert_eq!(failed["steps"][1]["result"]["matched"], true);
    assert_eq!(failed["steps"][1]["result"]["nextNodeId"], json!(email));
    assert_eq!(
        failed["steps"][2]["attempts"][0]["error"]["code"],
        "BUSINESS_PROCESS_EMAIL_ADDRESS"
    );
    let first = &failed["steps"][2]["lastFailureId"];
    assert!(first.is_string());
    let retry = json!({"runId": run, "lastFailureId": first});
    let a = send(
        &fixture.app,
        &fixture.owner_token,
        "runs/retry",
        Some(retry.clone()),
    );
    let b = send(
        &fixture.app,
        &fixture.owner_token,
        "runs/retry",
        Some(retry.clone()),
    );
    let (a, b) = tokio::join!(a, b);
    let mut outcomes = [a?, b?];
    outcomes.sort_unstable_by_key(|(status, _)| *status);
    assert_eq!(outcomes[0].0, StatusCode::OK);
    assert_eq!(outcomes[1].0, StatusCode::BAD_REQUEST);
    assert_eq!(outcomes[1].1["code"], "BUSINESS_PROCESS_FAILURE_CHANGED");
    assert!(run_one(pool, fixture.state.clock.now()).await?);

    let refailed = fixture.ok(&path, None).await?;
    assert_eq!(refailed["version"]["id"], published["versionId"]);
    assert_eq!(refailed["version"]["layout"], layout);
    assert_eq!(refailed["steps"][0], failed["steps"][0]);
    assert_eq!(refailed["steps"][1], failed["steps"][1]);
    let second = &refailed["steps"][2]["lastFailureId"];
    assert!(second.is_string());
    assert_ne!(second, first);
    assert_eq!(
        refailed["steps"][2]["attempts"][0],
        failed["steps"][2]["attempts"][0]
    );
    assert_eq!(refailed["steps"][2]["attempts"][1]["attemptNumber"], 2);
    error(
        &fixture.app,
        &fixture.owner_token,
        "runs/retry",
        Some(retry),
        "BUSINESS_PROCESS_FAILURE_CHANGED",
    )
    .await?;
    assert_eq!(fixture.ok(&path, None).await?, refailed);
    let (cycles, notices): (i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM audit_logs WHERE org_id = $1 AND entity_id = $2 AND data->>'operation' = 'retry'),
           (SELECT count(*) FROM notifications WHERE org_id = $1)",
    )
    .bind(org)
    .bind(run)
    .fetch_one(pool)
    .await?;
    assert_eq!((cycles, notices), (1, 2));

    let (_, another_membership) = fixture.issue().await?;
    let waiting = fixture.publish_expiration(another_membership).await?;
    let email_id: athletica_core::ids::OrgEmailId = sqlx::query_scalar(
        "WITH mail AS (
            INSERT INTO org_emails (org_id, to_addresses, subject, text_body, html_body)
            VALUES ($1, ARRAY['test@example.com'], 'Письмо', 'Текст письма', '') RETURNING id
         ), waiting_run AS (
            UPDATE business_process_runs SET state = 'WAITING_EMAIL', current_node_id = $3, started_at = $4
            WHERE (org_id, id) = ($1, $2) RETURNING id
         ), step AS (
            INSERT INTO business_process_steps (org_id, run_id, node_id, state, email_id, attempt_count, started_at)
            SELECT $1, waiting_run.id, $3, 'WAITING_EMAIL', mail.id, 1, $4 FROM waiting_run, mail
            RETURNING id, email_id
         )
         INSERT INTO business_process_step_attempts (org_id, step_id, attempt_number, started_at, input_values)
         SELECT $1, id, 1, $4, jsonb_build_object('emailId', email_id) FROM step
         RETURNING (input_values->>'emailId')::uuid",
    )
    .bind(org)
    .bind(waiting)
    .bind(email)
    .bind(NOW.to_sqlx())
    .fetch_one(pool)
    .await?;
    let waiting_path = format!("runs/detail?id={waiting}");
    let waiting = fixture.ok(&waiting_path, None).await?;
    assert_eq!(waiting["run"]["state"], "WAITING_EMAIL");
    assert!(waiting["run"]["finishedAt"].is_null());
    assert!(waiting["nextAttemptAt"].is_null());
    assert_eq!(waiting["currentNodeId"], json!(email));
    assert_eq!(waiting["steps"][0]["state"], "WAITING_EMAIL");
    assert_eq!(
        waiting["steps"][0]["email"],
        json!({"id": email_id, "status": "PENDING"})
    );
    assert_eq!(
        waiting["steps"][0]["attempts"][0]["inputValues"],
        json!({"emailId": email_id})
    );
    assert!(waiting["steps"][0]["attempts"][0]["outcome"].is_null());
    assert!(waiting["steps"][0]["attempts"][0]["error"].is_null());
    assert_eq!(waiting["steps"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[tokio::test]
async fn unsupported_published_node_failure_is_visible_over_http() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    let org = fixture.membership.ctx.org_id;
    let draft = fixture
        .ok(
            "create",
            Some(json!({
                "name": "Проверка истории", "eventType": "MembershipExpired"
            })),
        )
        .await?;
    let start: BusinessProcessNodeId =
        serde_json::from_value(draft["definition"]["startNodeId"].clone())?;
    let process: athletica_core::ids::BusinessProcessId =
        serde_json::from_value(draft["id"].clone())?;
    let version: athletica_core::ids::BusinessProcessVersionId = sqlx::query_scalar(
        "INSERT INTO business_process_versions (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
        VALUES ($1, $2, 'MembershipExpired', 1, $3, $4, '{\"positions\":{}}', $5) RETURNING id"
    )
    .bind(org)
    .bind(process)
    .bind(start)
    .bind(json!({"schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start, "nodes": [
        {"type": "unknown", "id": start}
    ]}))
    .bind(NOW.to_sqlx())
    .fetch_one(pool)
    .await?;
    sqlx::query(
        "INSERT INTO business_process_bindings (org_id, event_type, active_version_id, revision)
         VALUES ($1, 'MembershipExpired', $2, 1)",
    )
    .bind(org)
    .bind(version)
    .execute(pool)
    .await?;

    let (_, membership_id) = fixture.issue().await?;
    let run = fixture.publish_expiration(membership_id).await?;
    assert!(run_one(pool, NOW).await?);
    let detail = fixture.ok(&format!("runs/detail?id={run}"), None).await?;
    assert_eq!(detail["run"]["state"], "FAILED");
    assert_eq!(detail["run"]["version"]["id"], json!(version));
    assert_eq!(
        detail["version"],
        json!({
            "id": version, "versionNumber": 1, "publishedAt": NOW,
            "definition": null, "layout": null
        })
    );
    assert_eq!(detail["steps"][0]["nodeId"], json!(start));
    assert_eq!(detail["steps"][0]["state"], "FAILED");
    assert_eq!(detail["steps"][0]["attempts"][0]["attemptNumber"], 1);
    assert_eq!(
        detail["steps"][0]["attempts"][0]["error"]["code"],
        "BUSINESS_PROCESS_DEFINITION"
    );
    assert!(detail["steps"][0]["attempts"][0]["error"]["message"].is_string());
    Ok(())
}

#[tokio::test]
async fn validation_preview_and_publication_agree_on_issue_addresses() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let draft = fixture
        .ok(
            "create",
            Some(json!({"eventType": "MembershipExpired", "name": "Проверка"})),
        )
        .await?;
    let id = draft["id"].as_str().expect("id процесса");
    let detail_path = format!("detail?id={id}");
    let before = fixture.ok(&detail_path, None).await?;
    let [start, condition, email, end] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    let definition = json!({
        "schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start,
        "nodes": [
            {"id": start, "type": "start", "next": condition},
            {"id": condition, "type": "condition", "onTrue": email, "condition": {
                "type": "compare", "comparison": {"field": "remaining_sessions", "operator": "eq", "value": {"type": "number", "value": 0}}
            }},
            {"id": email, "type": "email_send", "next": end, "text": [{"type": "text", "text": "Текст"}]},
            {"id": end, "type": "end"}
        ]
    });
    let checked = fixture
        .ok("validate", Some(json!({ "definition": definition })))
        .await?;
    let targets: Vec<_> = checked["issues"]
        .as_array()
        .expect("проблемы схемы")
        .iter()
        .map(|issue| &issue["target"])
        .collect();
    assert_eq!(targets.len(), 3);
    assert!(
        targets.contains(&&json!({"kind": "output", "nodeId": condition, "output": "onFalse"}))
    );
    for path in ["recipient", "subject"] {
        assert!(targets.contains(&&json!({"kind": "field", "nodeId": email, "path": path})));
    }
    assert_eq!(fixture.ok(&detail_path, None).await?, before);

    let saved = fixture
        .ok(
            "save-draft",
            Some(json!({
                "id": id, "name": draft["name"], "expectedDraftRevision": draft["draftRevision"],
                "layout": {"positions": {}, "viewport": null}, "definition": definition,
            })),
        )
        .await?;
    let after_save = fixture.ok(&detail_path, None).await?;
    for (path, body) in [
        (
            "preview",
            json!({"definition": saved["definition"], "membershipId": MembershipId::generate()}),
        ),
        (
            "publish",
            json!({"id": id, "expectedDraftRevision": saved["draftRevision"], "expectedBindingRevision": after_save["bindingRevision"]}),
        ),
    ] {
        let (status, error) = send(&fixture.app, &fixture.owner_token, path, Some(body)).await?;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["issues"], checked["issues"], "{path}");
        assert_eq!(error["code"], checked["issues"][0]["code"]);
        assert!(error["fields"].is_null());
    }
    assert_eq!(fixture.ok(&detail_path, None).await?, after_save);
    Ok(())
}

#[tokio::test]
async fn validation_and_preview_stop_at_definition_size_limits() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let too_many_nodes: Vec<_> = (0..101)
        .map(|_| json!({"type": "end", "id": BusinessProcessNodeId::generate()}))
        .collect();
    let oversized_text = json!([{
        "type": "membership_extend", "id": BusinessProcessNodeId::generate(),
        "reason": [{"type": "text", "text": "а".repeat(128 * 1024)}]
    }]);

    for (nodes, code) in [
        (json!(too_many_nodes), "BUSINESS_PROCESS_NODE_LIMIT"),
        (oversized_text, "BUSINESS_PROCESS_SIZE_LIMIT"),
    ] {
        let definition = json!({
            "schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": null, "nodes": nodes,
        });
        let issues = json!([{ "code": code, "scope": "process", "target": { "kind": "palette" } }]);
        let checked = fixture
            .ok("validate", Some(json!({ "definition": definition })))
            .await?;
        assert_eq!(checked["issues"], issues);

        let (status, error) = send(
            &fixture.app,
            &fixture.owner_token,
            "preview",
            Some(json!({"definition": definition, "membershipId": MembershipId::generate()})),
        )
        .await?;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(error["code"], code);
        assert_eq!(error["issues"], issues);
    }
    Ok(())
}
