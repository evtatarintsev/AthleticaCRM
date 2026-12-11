use std::collections::HashSet;

use anyhow::Context as _;
use athletica_core::ids::{BusinessProcessVersionId, ClientId, EmployeeId, TaskId};
use athletica_core::permissions::UserPermission;
use jiff::civil::date;
use sqlx::types::Json;

use crate::business_processes::PublishedDefinition;
use crate::business_processes::context::MembershipContext;
use crate::business_processes::drafts::{SaveDraft, save_draft};
use crate::business_processes::evaluation::evaluate;
use crate::business_processes::nodes::PublishedNode;
use crate::business_processes::preparation::prepare_task;
use crate::tasks::create_by_system;
use crate::testing::{Issue, MembershipFixture};

use super::*;

#[test]
fn all_catalog_graphs_validate_in_both_languages() -> anyhow::Result<()> {
    let mut keys = HashSet::new();
    for template in Template::ALL {
        assert!(keys.insert(template.key()));
        assert_ne!(template.name(Lang::Ru), template.name(Lang::En));
        assert_ne!(
            template.description(Lang::Ru),
            template.description(Lang::En)
        );
        for lang in [Lang::Ru, Lang::En] {
            assert_eq!(Template::by_key(template.key(), lang)?, template);
            let (definition, layout) = template.new_draft(lang)?;
            let published = validate_for_execution(&definition, lang)?;
            assert_eq!(published.event_type, template.event_type());
            assert_eq!(layout.positions.len(), published.nodes.len());
            assert!(
                published
                    .nodes
                    .iter()
                    .all(|node| layout.positions.contains_key(&node.id()))
            );
        }
    }
    assert!(matches!(
        Template::by_key("unknown", Lang::En),
        Err(error) if error.code() == "BUSINESS_PROCESS_TEMPLATE_NOT_FOUND"
    ));
    Ok(())
}

#[tokio::test]
async fn copies_stay_independent_and_preserve_the_active_version() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let db = &fixture.db;
    let ctx = &fixture.ctx;
    let (other, _) = fixture.other_org().await?;
    let mut conn = db.pool.acquire().await?;
    let mut denied = ctx.clone();
    denied.employee.is_owner = false;
    denied
        .employee
        .permissions
        .revoked
        .insert(UserPermission::CanManageBusinessProcesses);
    assert!(matches!(
        install_template(
            Actor::Employee(&denied),
            &mut conn,
            Template::DEFAULT,
            Lang::Ru
        )
        .await,
        Err(error) if error.code() == "PERMISSION_DENIED"
    ));

    let active =
        install_template(Actor::Employee(ctx), &mut conn, Template::DEFAULT, Lang::Ru).await?;
    let version = BusinessProcessVersionId::generate();
    let published = validate_for_execution(&active.definition, Lang::Ru)?;
    sqlx::query(
        "INSERT INTO business_process_versions
             (id, org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
         VALUES ($1, $2, $3, 'MembershipExpired', 1, $4, $5, $6, '2026-10-16 12:00+00')",
    )
    .bind(version)
    .bind(ctx.org_id)
    .bind(active.id)
    .bind(published.start_node_id)
    .bind(Json(&published))
    .bind(Json(&active.layout))
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO business_process_bindings (org_id, event_type, active_version_id, revision)
         VALUES ($1, 'MembershipExpired', $2, 1)",
    )
    .bind(ctx.org_id)
    .bind(version)
    .execute(&mut *conn)
    .await?;

    let template = Template::ExtendAndNotify;
    let first = install_template(Actor::Employee(ctx), &mut conn, template, Lang::En).await?;
    let foreign = install_template(Actor::Employee(&other), &mut conn, template, Lang::Ru).await?;
    assert_eq!(first.name, template.name(Lang::En));
    assert_eq!(foreign.name, template.name(Lang::Ru));

    let mut tx = db.pool.begin().await?;
    let start = first.definition.start_node_id;
    let edited = save_draft(
        ctx,
        &mut tx,
        SaveDraft {
            id: first.id,
            expected_revision: first.revision,
            name: NonBlankName::try_from("Edited".to_owned())?,
            definition: DraftDefinition {
                nodes: first.definition.nodes[..1].to_vec(),
                ..first.definition.clone()
            },
            layout: Layout::default(),
        },
    )
    .await?;
    tx.commit().await?;
    assert_eq!(edited.definition.start_node_id, start);

    let second = install_template(Actor::Employee(ctx), &mut conn, template, Lang::En).await?;
    assert_ne!(second.id, first.id);
    assert_ne!(second.id, foreign.id);
    for node in &first.definition.nodes {
        assert!(!second.layout.positions.contains_key(&node.id()));
        assert!(!foreign.layout.positions.contains_key(&node.id()));
    }
    assert_eq!(second.name, first.name);
    assert_eq!(second.definition.nodes.len(), first.definition.nodes.len());
    assert_eq!(second.revision, 0);

    let stored_edit: Draft = sqlx::query_as(
        "SELECT id, name, draft_revision, draft_definition, draft_layout
         FROM business_processes WHERE org_id = $1 AND id = $2",
    )
    .bind(ctx.org_id)
    .bind(first.id)
    .fetch_one(&mut *conn)
    .await?;
    assert_eq!(stored_edit, edited);

    let (stored_foreign, stored_layout, key, revision): (
        Json<DraftDefinition>,
        Json<Layout>,
        String,
        i32,
    ) = sqlx::query_as(
        "SELECT draft_definition, draft_layout, template_key, template_revision
             FROM business_processes WHERE org_id = $1 AND id = $2",
    )
    .bind(other.org_id)
    .bind(foreign.id)
    .fetch_one(&mut *conn)
    .await?;
    assert_eq!(stored_foreign.0, foreign.definition);
    assert_eq!(stored_layout.0, foreign.layout);
    assert_eq!(
        (key.as_str(), revision),
        (template.key(), template.revision())
    );

    let binding: (BusinessProcessVersionId, i64, Json<PublishedDefinition>) = sqlx::query_as(
        "SELECT b.active_version_id, b.revision, v.definition
         FROM business_process_bindings b
         JOIN business_process_versions v ON v.org_id = b.org_id AND v.id = b.active_version_id
         WHERE b.org_id = $1 AND b.event_type = 'MembershipExpired'",
    )
    .bind(ctx.org_id)
    .fetch_one(&mut *conn)
    .await?;
    assert_eq!(binding, (version, 1, Json(published)));
    let versions: i64 = sqlx::query_scalar("SELECT count(*) FROM business_process_versions")
        .fetch_one(&mut *conn)
        .await?;
    assert_eq!(versions, 1);
    Ok(())
}

#[tokio::test]
async fn starter_routes_unlimited_to_an_unassigned_client_task() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let client = fixture.client().await?;
    let unlimited = fixture
        .issue(
            client,
            Issue {
                name: "Безлимитный абонемент".into(),
                sessions: None,
                ..Issue::default()
            },
        )
        .await?;
    let empty = fixture.issue(client, Issue::default()).await?;
    fixture.set_remaining(empty.terms().id, 0).await?;
    let positive = fixture.issue(client, Issue::default()).await?;
    let actor = Actor::System(&fixture.system);
    let mut tx = fixture.db.pool.begin().await?;
    let draft = install_template(actor, &mut tx, Template::DEFAULT, Lang::Ru).await?;
    let graph = validate_for_execution(&draft.definition, Lang::Ru)?;
    let node = |id| {
        graph
            .nodes
            .iter()
            .find(|node| node.id() == id)
            .context("узел перехода отсутствует")
    };
    let PublishedNode::Start {
        next: eligibility, ..
    } = node(graph.start_node_id)?
    else {
        anyhow::bail!("в стартовом шаблоне нужен начальный узел");
    };
    let PublishedNode::Condition {
        condition: eligible,
        on_true: remaining,
        on_false: stop,
        ..
    } = node(*eligibility)?
    else {
        anyhow::bail!("активность и истечение срока проверяются шлюзом");
    };
    let PublishedNode::Condition {
        condition: is_empty,
        on_true: close,
        on_false: review,
        ..
    } = node(*remaining)?
    else {
        anyhow::bail!("нулевой остаток проверяется шлюзом");
    };
    assert!(matches!(node(*stop)?, PublishedNode::End { .. }));
    assert!(matches!(
        node(*close)?,
        PublishedNode::MembershipClose { .. }
    ));

    let today = date(2026, 11, 20);
    let unlimited_id = unlimited.terms().id;
    let unlimited = MembershipContext::load(actor, &mut tx, unlimited_id, today).await?;
    let (_, end_date) = unlimited.term_dates();
    let end_date = end_date.context("активированному абонементу нужна дата окончания")?;
    let current = MembershipContext::load(actor, &mut tx, unlimited_id, end_date).await?;
    assert!(!evaluate(&current, eligible)?);
    assert!(evaluate(&unlimited, eligible)?);
    assert!(!evaluate(&unlimited, is_empty)?);
    let positive = MembershipContext::load(actor, &mut tx, positive.terms().id, today).await?;
    assert!(evaluate(&positive, eligible)?);
    assert!(!evaluate(&positive, is_empty)?);
    let empty = MembershipContext::load(actor, &mut tx, empty.terms().id, today).await?;
    assert!(evaluate(&empty, eligible)?);
    assert!(evaluate(&empty, is_empty)?);

    let PublishedNode::TaskCreate {
        title,
        description,
        due_in_days,
        assignee,
        next,
        ..
    } = node(*review)?
    else {
        anyhow::bail!("ветка без числового остатка создаёт задачу");
    };
    let task = prepare_task(
        &unlimited,
        &mut tx,
        title,
        description,
        *due_in_days,
        *assignee,
    )
    .await?;
    assert_eq!(task.assignee_id, None);
    assert_eq!(task.client_id, client);
    assert!(task.description.contains("Безлимитный абонемент"));
    assert!(
        task.description
            .contains(&format!("Дата окончания: {end_date}"))
    );
    assert!(matches!(node(*next)?, PublishedNode::End { .. }));

    let task_id = TaskId::generate();
    create_by_system(
        actor,
        &mut tx,
        task_id,
        task,
        MembershipFixture::noon(today)?,
    )
    .await?;
    tx.commit().await?;
    let stored: (ClientId, Option<EmployeeId>) =
        sqlx::query_as("SELECT client_id, assignee_id FROM tasks WHERE org_id = $1 AND id = $2")
            .bind(fixture.ctx.org_id)
            .bind(task_id)
            .fetch_one(&fixture.db.pool)
            .await?;
    assert_eq!(stored, (client, None));
    Ok(())
}
