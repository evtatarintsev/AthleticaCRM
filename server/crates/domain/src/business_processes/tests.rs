//! Проверки формата хранения определений бизнес-процессов.

use athletica_core::enums::{
    BusinessProcessRunState, BusinessProcessStepState, db_code, from_db_code,
};
use serde_json::{Value, json};

use super::*;

/// Устойчивый UUID узла для примеров определения и layout.
fn node(n: u8) -> BusinessProcessNodeId {
    BusinessProcessNodeId(format!("0195f1a0-0000-7000-8000-{n:012}").parse().unwrap())
}

/// Полное определение с каждым типом узла и вложенными условиями.
fn published_graph() -> Value {
    json!({
        "schemaVersion": 1,
        "eventType": "MembershipExpired",
        "startNodeId": node(1),
        "nodes": [
            {"type": "start", "id": node(1), "next": node(2)},
            {
                "type": "condition", "id": node(2), "onTrue": node(3), "onFalse": node(4),
                "condition": {"type": "all", "conditions": [
                    {"type": "compare", "comparison": {
                        "field": "membership_state", "operator": "eq",
                        "value": {"type": "membership_state", "value": "ACTIVE"}
                    }},
                    {"type": "any", "conditions": [
                        {"type": "compare", "comparison": {
                            "field": "remaining_sessions", "operator": "eq",
                            "value": {"type": "number", "value": 0}
                        }},
                        {"type": "compare", "comparison": {
                            "field": "unlimited", "operator": "eq",
                            "value": {"type": "boolean", "value": false}
                        }}
                    ]},
                    {"type": "compare", "comparison": {
                        "field": "term_position", "operator": "eq",
                        "value": {"value": "EXPIRED", "type": "term_position"}
                    }},
                    {"type": "compare", "comparison": {
                        "field": "freeze_state", "operator": "ne",
                        "value": {"type": "freeze_state", "value": "ACTIVE"}
                    }}
                ]}
            },
            {"type": "membership_close", "id": node(3), "next": node(8)},
            {
                "type": "membership_extend", "id": node(4), "next": node(5),
                "days": 7, "reason": [{"type": "text", "text": "Продление"}]
            },
            {
                "type": "task_create", "id": node(5), "next": node(6),
                "title": [{"type": "text", "text": "Проверить абонемент"}],
                "description": [{"type": "field", "field": "membership_end_date"}],
                "dueInDays": 0, "assignee": {"type": "unassigned"}
            },
            {
                "type": "notification_send", "id": node(6), "next": node(7),
                "recipient": {"type": "issuer"},
                "title": [{"type": "field", "field": "membership_name"}],
                "text": [{"type": "field", "field": "remaining_sessions"}]
            },
            {
                "type": "email_send", "id": node(7), "next": node(8),
                "recipient": {"type": "client_primary_email"},
                "subject": [{"type": "text", "text": "Срок абонемента"}],
                "text": [
                    {"type": "text", "text": "Здравствуйте, "},
                    {"type": "field", "field": "client_name"}
                ]
            },
            {"type": "end", "id": node(8)}
        ]
    })
}

#[test]
fn complete_graph_round_trips_in_both_formats() {
    let json = published_graph();
    let definition: PublishedDefinition = serde_json::from_value(json.clone()).unwrap();
    let draft: DraftDefinition = serde_json::from_value(json.clone()).unwrap();
    let text = json.to_string();

    assert_eq!(definition.start_node_id, node(1));
    assert_eq!(definition.nodes[1].id(), node(2));
    assert_eq!(
        serde_json::from_str::<PublishedDefinition>(&text).unwrap(),
        definition
    );
    assert_eq!(
        serde_json::from_str::<DraftDefinition>(&text).unwrap(),
        draft
    );
    assert_eq!(serde_json::to_value(definition).unwrap(), json);
    assert_eq!(serde_json::to_value(draft).unwrap(), json);
}

#[test]
fn graph_definitions_require_named_fields() {
    let graph = published_graph();
    let empty = json!([1, "MembershipExpired", null, []]);
    let complete = json!([
        graph["schemaVersion"],
        graph["eventType"],
        graph["startNodeId"],
        graph["nodes"]
    ]);

    for array in [empty, complete] {
        let json = array.to_string();
        assert!(serde_json::from_value::<DraftDefinition>(array.clone()).is_err());
        assert!(serde_json::from_value::<PublishedDefinition>(array).is_err());
        assert!(serde_json::from_str::<DraftDefinition>(&json).is_err());
        assert!(serde_json::from_str::<PublishedDefinition>(&json).is_err());
    }

    let incomplete = r#"{"schemaVersion":1,"eventType":"MembershipExpired","nodes":[]}"#;
    let draft: DraftDefinition = serde_json::from_str(incomplete).unwrap();
    assert_eq!(draft.start_node_id, None);
    assert!(serde_json::from_str::<PublishedDefinition>(incomplete).is_err());
}

#[test]
fn comparison_requires_named_fields() {
    assert_graphs_reject_comparison(
        json!(["remaining_sessions", "eq", {"type": "number", "value": 0}]),
    );
}

#[test]
fn comparison_value_requires_named_fields() {
    assert_graphs_reject_comparison(json!({
        "field": "remaining_sessions", "operator": "eq", "value": ["number", 0]
    }));
}

#[test]
fn nested_graph_objects_require_named_fields() {
    assert_graphs_reject_fields([
        ("/nodes/7", json!(["end", node(8)])),
        (
            "/nodes/1/condition/conditions/1/conditions/0",
            json!(["compare", {"field": "remaining_sessions", "operator": "eq",
                "value": {"type": "number", "value": 0}}]),
        ),
        ("/nodes/4/assignee", json!(["unassigned"])),
        ("/nodes/5/recipient", json!(["issuer"])),
        ("/nodes/6/recipient", json!(["client_primary_email"])),
        ("/nodes/6/text/0", json!(["text", "hello"])),
    ]);
}

#[test]
fn graph_enums_require_registered_strings() {
    let condition = "/nodes/1/condition/conditions/1/conditions/0";
    let comparison = format!("{condition}/comparison");
    let membership_state = "/nodes/1/condition/conditions/0/comparison/value";
    assert_graphs_reject_fields([
        ("/eventType", json!({"MembershipExpired": null})),
        ("/nodes/0/type", json!(0)),
        (&format!("{condition}/type"), json!(2)),
        (
            &format!("{comparison}/field"),
            json!({"remaining_sessions": null}),
        ),
        (&format!("{comparison}/operator"), json!({"eq": null})),
        (&format!("{comparison}/value/type"), json!({"number": null})),
        (
            &format!("{membership_state}/value"),
            json!({"ACTIVE": null}),
        ),
        (
            membership_state,
            json!({"type": "term_position", "value": {"EXPIRED": null}}),
        ),
        (
            membership_state,
            json!({"type": "freeze_state", "value": {"ACTIVE": null}}),
        ),
        ("/nodes/4/assignee/type", json!(0)),
        ("/nodes/5/recipient/type", json!(1)),
        ("/nodes/6/recipient/type", json!(0)),
        ("/nodes/6/text/0/type", json!(0)),
        ("/nodes/6/text/1/field", json!({"client_name": null})),
    ]);
}

/// Подставляет каждое неверное поле в корректный граф и проверяет все способы чтения.
fn assert_graphs_reject_fields<'a>(fields: impl IntoIterator<Item = (&'a str, Value)>) {
    let mut accepted = Vec::new();
    for (path, value) in fields {
        let mut graph = published_graph();
        *graph.pointer_mut(path).unwrap() = value.clone();
        let json = graph.to_string();
        for (decoder, rejected) in [
            (
                "черновик из строки",
                serde_json::from_str::<DraftDefinition>(&json).is_err(),
            ),
            (
                "черновик из значения",
                serde_json::from_value::<DraftDefinition>(graph.clone()).is_err(),
            ),
            (
                "публикация из строки",
                serde_json::from_str::<PublishedDefinition>(&json).is_err(),
            ),
            (
                "публикация из значения",
                serde_json::from_value::<PublishedDefinition>(graph).is_err(),
            ),
        ] {
            if !rejected {
                accepted.push((path, value.clone(), decoder));
            }
        }
    }
    assert!(
        accepted.is_empty(),
        "Приняты поля неверного формата: {accepted:?}"
    );
}

#[test]
fn layout_objects_require_named_fields() {
    let id = node(1).to_string();
    let mut accepted = Vec::new();
    for layout in [
        json!([{}, null]),
        json!({"positions": {id: [1, 2]}}),
        json!({"positions": {}, "viewport": [1, 2, 1.5]}),
    ] {
        let json = layout.to_string();
        for (decoder, rejected) in [
            ("из строки", serde_json::from_str::<Layout>(&json).is_err()),
            (
                "из значения",
                serde_json::from_value::<Layout>(layout).is_err(),
            ),
        ] {
            if !rejected {
                accepted.push((json.clone(), decoder));
            }
        }
    }
    assert!(
        accepted.is_empty(),
        "Приняты позиционные поля: {accepted:?}"
    );
}

/// Проверяет сравнение во вложенном условии для обоих способов чтения JSON.
fn assert_graphs_reject_comparison(comparison: Value) {
    let mut graph = published_graph();
    graph["nodes"][1]["condition"]["conditions"][1]["conditions"][0]["comparison"] = comparison;
    let json = graph.to_string();
    for rejected in [
        serde_json::from_str::<DraftDefinition>(&json).is_err(),
        serde_json::from_value::<DraftDefinition>(graph.clone()).is_err(),
        serde_json::from_str::<PublishedDefinition>(&json).is_err(),
        serde_json::from_value::<PublishedDefinition>(graph).is_err(),
    ] {
        assert!(rejected, "{json}");
    }
}

#[test]
fn recipient_variants_refuse_fields_they_do_not_define() {
    for (index, field, kind) in [
        (4, "assignee", "unassigned"),
        (4, "assignee", "issuer"),
        (5, "recipient", "issuer"),
        (6, "recipient", "client_primary_email"),
        (6, "recipient", "issuer"),
    ] {
        let mut graph = published_graph();
        graph["nodes"][index][field] = json!({"type": kind});
        assert!(serde_json::from_value::<DraftDefinition>(graph.clone()).is_ok());
        assert!(serde_json::from_value::<PublishedDefinition>(graph.clone()).is_ok());

        graph["nodes"][index][field]["employeeId"] = json!("not-a-uuid");
        assert!(
            serde_json::from_value::<DraftDefinition>(graph.clone()).is_err(),
            "{index}: {field} {kind}"
        );
        assert!(
            serde_json::from_value::<PublishedDefinition>(graph).is_err(),
            "{index}: {field} {kind}"
        );
    }
}

#[test]
fn draft_preserves_incomplete_settings_and_node_ids() {
    let mut draft: DraftDefinition = serde_json::from_value(json!({
        "schemaVersion": 1,
        "eventType": "MembershipExpired",
        "startNodeId": node(1),
        "nodes": [
            {"type": "start", "id": node(1), "next": node(2)},
            {"type": "email_send", "id": node(2), "recipient": {"type": "employee"}},
            {"type": "condition", "id": node(3), "condition": {"type": "compare", "comparison": {
                "field": "remaining_sessions"
            }}},
            {"type": "end", "id": node(4)}
        ]
    }))
    .unwrap();

    let DraftNode::EmailSend { subject, .. } = &mut draft.nodes[1] else {
        panic!("Второй узел должен быть email");
    };
    *subject = Some(vec![nodes::TextFragment::Text {
        text: "Срок абонемента".into(),
    }]);
    draft.nodes.reverse();
    let saved = serde_json::to_value(&draft).unwrap();
    assert!(serde_json::from_value::<PublishedDefinition>(saved.clone()).is_err());

    let reopened: DraftDefinition = serde_json::from_value(saved).unwrap();
    assert_eq!(reopened, draft);
    assert_eq!(reopened.start_node_id, Some(node(1)));
    assert_eq!(reopened.nodes[2].id(), node(2));
    assert!(matches!(
        reopened.nodes[2],
        DraftNode::EmailSend {
            next: None,
            recipient: Some(nodes::EmailRecipient::Employee { employee_id: None }),
            ..
        }
    ));
}

#[test]
fn layout_uses_node_ids_and_is_stored_separately() {
    let definition: PublishedDefinition = serde_json::from_value(published_graph()).unwrap();
    let mut layout = Layout {
        positions: BTreeMap::from([(definition.start_node_id, Position { x: 1.0, y: 2.0 })]),
        viewport: Some(Viewport {
            x: 3.0,
            y: 4.0,
            zoom: 1.5,
        }),
    };

    let layout_json = serde_json::to_value(&layout).unwrap();
    assert_eq!(layout_json["positions"][node(1).to_string()]["x"], 1.0);
    assert_eq!(
        serde_json::from_value::<Layout>(layout_json.clone()).unwrap(),
        layout
    );
    assert_eq!(
        serde_json::from_str::<Layout>(&layout_json.to_string()).unwrap(),
        layout
    );

    let definition_json = serde_json::to_value(&definition).unwrap();
    layout
        .positions
        .insert(node(1), Position { x: 100.0, y: -3.0 });
    assert_ne!(serde_json::to_value(&layout).unwrap(), layout_json);
    assert_eq!(serde_json::to_value(&definition).unwrap(), definition_json);
    assert!(definition_json.get("positions").is_none());
    let mut with_layout = definition_json;
    with_layout["layout"] = layout_json;
    assert!(serde_json::from_value::<PublishedDefinition>(with_layout).is_err());
}

#[test]
fn refuses_unknown_types_and_invalid_values() {
    for (path, value) in [
        ("/schemaVersion", json!(2)),
        ("/eventType", json!("SessionCompleted")),
        ("/startNodeId", json!("not-a-uuid")),
        ("/nodes/0/type", json!("script")),
        ("/nodes/0/next", json!("not-a-uuid")),
        ("/nodes/1/condition/type", json!("eval")),
        (
            "/nodes/1/condition/conditions/0/comparison/field",
            json!("unknown_field"),
        ),
        (
            "/nodes/1/condition/conditions/0/comparison/operator",
            json!("contains"),
        ),
        (
            "/nodes/1/condition/conditions/0/comparison/value/value",
            json!("PAUSED"),
        ),
        (
            "/nodes/1/condition/conditions/1/conditions/0/comparison/value/value",
            json!(null),
        ),
        (
            "/nodes/1/condition/conditions/1/conditions/0/comparison/value/value",
            json!(-1),
        ),
        ("/nodes/3/days", json!(0)),
        ("/nodes/3/days", json!(-1)),
        ("/nodes/4/dueInDays", json!(1.5)),
        ("/nodes/4/assignee/type", json!("client_owner")),
        ("/nodes/5/recipient/type", json!("unassigned")),
        ("/nodes/6/recipient/type", json!("all_contacts")),
        ("/nodes/6/text/1/field", json!("arbitrary_expression")),
    ] {
        let mut json = published_graph();
        *json.pointer_mut(path).unwrap() = value;
        assert!(
            serde_json::from_value::<DraftDefinition>(json.clone()).is_err(),
            "{path}"
        );
        assert!(
            serde_json::from_value::<PublishedDefinition>(json).is_err(),
            "{path}"
        );
    }
}

#[test]
fn published_graph_requires_transitions_and_fixed_employee() {
    let mut missing_transition = published_graph();
    missing_transition["nodes"][1]["onFalse"] = Value::Null;

    let mut missing_employee = published_graph();
    missing_employee["nodes"][5]["recipient"] = json!({"type": "employee"});

    for incomplete in [missing_transition, missing_employee] {
        assert!(serde_json::from_value::<DraftDefinition>(incomplete.clone()).is_ok());
        assert!(serde_json::from_value::<PublishedDefinition>(incomplete).is_err());
    }
}

#[test]
fn run_and_step_states_use_storage_codes() {
    for (state, code) in [
        (BusinessProcessRunState::Ready, "READY"),
        (BusinessProcessRunState::WaitingEmail, "WAITING_EMAIL"),
        (BusinessProcessRunState::Failed, "FAILED"),
        (BusinessProcessRunState::Succeeded, "SUCCEEDED"),
    ] {
        assert_eq!(db_code(state), code);
        assert_eq!(
            from_db_code::<BusinessProcessRunState>(code).unwrap(),
            state
        );
    }
    for (state, code) in [
        (BusinessProcessStepState::Pending, "PENDING"),
        (BusinessProcessStepState::WaitingEmail, "WAITING_EMAIL"),
        (BusinessProcessStepState::Failed, "FAILED"),
        (BusinessProcessStepState::Succeeded, "SUCCEEDED"),
    ] {
        assert_eq!(db_code(state), code);
        assert_eq!(
            from_db_code::<BusinessProcessStepState>(code).unwrap(),
            state
        );
    }
    assert!(from_db_code::<BusinessProcessRunState>("PENDING").is_err());
    assert!(from_db_code::<BusinessProcessStepState>("RUNNING").is_err());
}
