//! Проверки структурных правил и технических пределов графа.

use serde_json::{Value, json};

use super::*;

fn node(n: usize) -> BusinessProcessNodeId {
    BusinessProcessNodeId(format!("0195f1a0-0000-7000-8000-{n:012}").parse().unwrap())
}

fn compare() -> Value {
    json!({
        "type": "compare",
        "comparison": {"field": "remaining_sessions", "operator": "ge", "value": {"type": "number", "value": 0}}
    })
}

fn graph(nodes: Vec<Value>) -> Value {
    json!({"schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": node(1), "nodes": nodes})
}

fn branch() -> Value {
    graph(vec![
        json!({"type": "start", "id": node(1), "next": node(2)}),
        json!({"type": "condition", "id": node(2), "onTrue": node(3), "onFalse": node(4), "condition": compare()}),
        json!({"type": "membership_close", "id": node(3), "next": node(5)}),
        json!({"type": "membership_close", "id": node(4), "next": node(5)}),
        json!({"type": "end", "id": node(5)}),
    ])
}

fn draft(value: Value) -> DraftDefinition {
    serde_json::from_value(value).unwrap()
}

fn assert_execution_error(value: Value, code: &str, id: usize) {
    let draft = draft(value);
    validate_draft(&draft, Lang::Ru).unwrap();
    let error = validate_for_execution(&draft, Lang::Ru).unwrap_err();
    assert_eq!(error.code(), code);
    assert!(error.to_string().contains(&node(id).to_string()), "{error}");
}

fn assert_limit(draft: &DraftDefinition, code: &str) {
    assert_eq!(validate_draft(draft, Lang::Ru).unwrap_err().code(), code);
    assert_eq!(
        validate_for_execution(draft, Lang::Ru).unwrap_err().code(),
        code
    );
}

#[test]
fn branches_can_converge_or_end_separately() {
    let mut definition = branch();
    assert_eq!(
        serde_json::to_value(validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap())
            .unwrap(),
        definition
    );

    definition["nodes"][3] = json!({"type": "end", "id": node(4)});
    validate_for_execution(&draft(definition), Lang::Ru).unwrap();
}

#[test]
fn a_branch_cannot_cycle_even_if_the_other_branch_ends() {
    for target in [2, 4] {
        let mut definition = branch();
        definition["nodes"][3]["next"] = json!(node(target));
        assert_execution_error(definition, "BUSINESS_PROCESS_CYCLE", 4);
    }
}

#[test]
fn missing_and_dangling_transitions_identify_the_source_node() {
    let mut definition = branch();
    definition["nodes"][1]["onFalse"] = Value::Null;
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_INCOMPLETE", 2);

    definition["nodes"][1]["onFalse"] = json!(node(10));
    assert_execution_error(definition, "BUSINESS_PROCESS_TRANSITION", 2);
}

#[test]
fn unreachable_and_duplicate_nodes_are_rejected() {
    let mut definition = branch();
    definition["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type": "end", "id": node(6)}));
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_UNREACHABLE", 6);

    definition["nodes"][5]["id"] = json!(node(5));
    let error = validate_draft(&draft(definition), Lang::Ru).unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_DUPLICATE_NODE");
    assert!(error.to_string().contains(&node(5).to_string()), "{error}");
}

#[test]
fn start_is_unique_and_has_no_incoming_edges() {
    let mut definition = branch();
    definition["nodes"][3]["next"] = json!(node(1));
    assert_execution_error(definition, "BUSINESS_PROCESS_START", 4);

    let mut definition = branch();
    definition["nodes"][4] = json!({"type": "start", "id": node(5), "next": node(4)});
    assert_execution_error(definition, "BUSINESS_PROCESS_START", 5);

    let mut definition = branch();
    definition["startNodeId"] = json!(node(2));
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_START", 2);
    definition["startNodeId"] = Value::Null;
    assert_execution_error(definition, "BUSINESS_PROCESS_START", 1);

    let no_start = draft(graph(vec![json!({"type": "end", "id": node(1)})]));
    assert_eq!(
        validate_for_execution(&no_start, Lang::Ru)
            .unwrap_err()
            .code(),
        "BUSINESS_PROCESS_START"
    );
}

#[test]
fn partial_draft_accepts_incomplete_conditions_and_recipients() {
    let mut definition = branch();
    definition["nodes"][1]["condition"]["comparison"]["value"] = Value::Null;
    assert_execution_error(definition, "BUSINESS_PROCESS_INCOMPLETE", 2);

    let mut definition = branch();
    definition["nodes"][2] = json!({
        "type": "task_create", "id": node(3), "next": node(5), "assignee": {"type": "employee"},
        "title": [{"type": "text", "text": "Проверить"}], "description": []
    });
    let incomplete = draft(definition.clone());
    validate_draft(&incomplete, Lang::Ru).unwrap();
    let stored = serde_json::to_string(&incomplete).unwrap();
    assert_eq!(
        serde_json::from_str::<DraftDefinition>(&stored).unwrap(),
        incomplete
    );
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_INCOMPLETE", 3);

    definition["nodes"][2]["assignee"] = json!({"type": "unassigned"});
    let published = validate_for_execution(&draft(definition), Lang::Ru).unwrap();
    assert!(matches!(
        published.nodes[2],
        PublishedNode::TaskCreate {
            due_in_days: None,
            ..
        }
    ));
}

#[test]
fn task_title_and_extension_reason_use_domain_whitespace_rules() {
    let task = json!({
        "type": "task_create", "id": node(2), "next": node(3),
        "assignee": {"type": "unassigned"}, "description": []
    });
    let extension = json!({
        "type": "membership_extend", "id": node(2), "next": node(3), "days": 1
    });
    for (field, mut action) in [("title", task), ("reason", extension)] {
        action[field] = json!([
            {"type": "text", "text": "\u{1F}"},
            {"type": "text", "text": " \u{1C}"}
        ]);
        let mut definition = graph(vec![
            json!({"type": "start", "id": node(1), "next": node(2)}),
            action,
            json!({"type": "end", "id": node(3)}),
        ]);
        let incomplete = draft(definition.clone());
        validate_draft(&incomplete, Lang::En).unwrap();
        let error = validate_for_execution(&incomplete, Lang::En).unwrap_err();
        assert_eq!(error.code(), "BUSINESS_PROCESS_INCOMPLETE");
        let expected = format!("Node {}. Fill in the {field} field", node(2));
        assert!(matches!(error, AppError::Domain { message, .. } if message == expected));

        for fragment in [
            json!({"type": "text", "text": "\u{85}"}),
            json!({"type": "field", "field": "client_name"}),
        ] {
            definition["nodes"][1][field] = json!([fragment]);
            validate_for_execution(&draft(definition.clone()), Lang::En).unwrap();
        }
    }
}

#[test]
fn conditions_require_compatible_values_supported_operators_and_nonempty_groups() {
    let mut definition = branch();
    definition["nodes"][1]["condition"]["comparison"]["value"] =
        json!({"type": "boolean", "value": true});
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_CONDITION", 2);

    definition["nodes"][1]["condition"]["comparison"]["field"] = json!("unlimited");
    assert_execution_error(definition.clone(), "BUSINESS_PROCESS_CONDITION", 2);

    definition["nodes"][1]["condition"]["comparison"]["operator"] = json!("eq");
    validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap();

    definition["nodes"][1]["condition"] = json!({"type": "any", "conditions": []});
    assert_execution_error(definition, "BUSINESS_PROCESS_CONDITION", 2);
}

#[test]
fn incompatible_comparison_reports_the_node_in_the_requested_language() {
    let mut definition = branch();
    definition["nodes"][1]["condition"]["comparison"] = json!({"field": "unlimited", "operator": "ge", "value": {"type": "boolean", "value": true}});
    let draft = draft(definition);
    for (lang, expected) in [
        (
            Lang::En,
            format!(
                "Node {}. The comparison field, operator, and value are incompatible",
                node(2)
            ),
        ),
        (
            Lang::Ru,
            format!(
                "Узел {}. Поле, оператор и значение сравнения несовместимы",
                node(2)
            ),
        ),
    ] {
        let error = validate_for_execution(&draft, lang).unwrap_err();
        assert_eq!(error.code(), "BUSINESS_PROCESS_CONDITION");
        assert!(matches!(error, AppError::Domain { message, .. } if message == expected));
    }
}

fn email_graph(subject: &str, body: &str) -> Value {
    let mut definition = branch();
    definition["nodes"][2] = json!({
        "type": "email_send", "id": node(3), "next": node(5),
        "recipient": {"type": "client_primary_email"},
        "subject": [{"type": "text", "text": subject}],
        "text": [{"type": "text", "text": body}]
    });
    definition
}

#[test]
fn literal_email_subject_cannot_contain_header_controls_in_a_complete_graph() {
    for subject in [
        "Line 1\nLine 2",
        "\r",
        "Title\t",
        "Title\u{2028}",
        "Title\u{2029}",
    ] {
        assert_execution_error(
            email_graph(subject, "Line 1\nLine 2"),
            "BUSINESS_PROCESS_EMAIL_SUBJECT",
            3,
        );
    }
    let definition = draft(email_graph("Title", "Line 1\nLine 2"));
    validate_for_execution(&definition, Lang::En).unwrap();
}

#[test]
fn draft_rejects_nul_in_email_body_with_the_node_and_field() {
    let definition = draft(email_graph("Title", "Before\0after"));
    let error = validate_draft(&definition, Lang::En).unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_TEXT_INVALID");
    let expected = format!(
        "Node {}. The text field contains the invalid character U+0000",
        node(3)
    );
    assert!(matches!(error, AppError::Domain { message, .. } if message == expected));
    assert_limit(&definition, "BUSINESS_PROCESS_TEXT_INVALID");
}

#[test]
fn unsupported_block_is_rejected_at_deserialization() {
    let mut definition = branch();
    definition["nodes"][2]["type"] = json!("custom_action");
    assert!(serde_json::from_value::<DraftDefinition>(definition).is_err());
}

#[test]
fn extension_requires_a_nonblank_reason() {
    let mut definition = branch();
    definition["nodes"][2] = json!({
        "type": "membership_extend", "id": node(3), "next": node(5), "days": 1,
        "reason": [{"type": "text", "text": " \t"}]
    });
    assert_execution_error(definition, "BUSINESS_PROCESS_INCOMPLETE", 3);
}

#[test]
fn node_limit_is_inclusive() {
    let chain =
        |len| {
            let mut nodes = vec![json!({"type": "start", "id": node(1), "next": node(2)})];
            nodes.extend((2..len).map(
                |id| json!({"type": "membership_close", "id": node(id), "next": node(id + 1)}),
            ));
            nodes.push(json!({"type": "end", "id": node(len)}));
            draft(graph(nodes))
        };
    validate_for_execution(&chain(100), Lang::Ru).unwrap();
    assert_limit(&chain(101), "BUSINESS_PROCESS_NODE_LIMIT");
}

#[test]
fn condition_depth_counts_the_root_and_comparison() {
    let mut definition = branch();
    let mut condition = compare();
    for _ in 1..5 {
        condition = json!({"type": "all", "conditions": [condition]});
    }
    definition["nodes"][1]["condition"] = condition.clone();
    validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap();

    definition["nodes"][1]["condition"] = json!({"type": "any", "conditions": [condition]});
    assert_limit(&draft(definition), "BUSINESS_PROCESS_CONDITION_DEPTH");
}

#[test]
fn comparison_budget_is_shared_by_the_whole_graph() {
    let mut definition = branch();
    definition["nodes"][1]["condition"] = json!({"type": "all", "conditions": vec![compare(); 99]});
    definition["nodes"][2] = json!({
        "type": "condition", "id": node(3), "onTrue": node(5), "onFalse": node(5), "condition": compare()
    });
    validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap();

    definition["nodes"][2]["condition"] =
        json!({"type": "any", "conditions": [compare(), compare()]});
    assert_limit(&draft(definition), "BUSINESS_PROCESS_COMPARISON_LIMIT");
}

#[test]
fn text_budget_counts_unicode_characters_across_fragments_of_one_field() {
    let mut definition = branch();
    definition["nodes"][2] = json!({
        "type": "membership_extend", "id": node(3), "next": node(5), "days": 1,
        "reason": [{"type": "text", "text": "я".repeat(5000)}, {"type": "text", "text": "я".repeat(5000)}]
    });
    validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap();

    definition["nodes"][2]["reason"][1]["text"] = json!("я".repeat(5001));
    assert_limit(&draft(definition), "BUSINESS_PROCESS_TEXT_LIMIT");
}

#[test]
fn serialized_json_budget_is_in_bytes_and_is_inclusive() {
    let mut definition = branch();
    let template = |text| {
        (0..5)
            .map(|_| json!({"type": "text", "text": text}))
            .collect::<Vec<_>>()
    };
    let mut nodes = Vec::new();
    for id in 6..10 {
        nodes.push(json!({
            "type": "notification_send", "id": node(id), "next": node(id + 1),
            "recipient": {"type": "issuer"}, "title": template("🟢".repeat(2000)),
            "text": template(if id == 9 { "b".to_owned() } else { "🟢".repeat(2000) })
        }));
    }
    nodes.last_mut().unwrap()["next"] = json!(node(5));
    definition["nodes"][3]["next"] = json!(node(6));
    definition["nodes"].as_array_mut().unwrap().extend(nodes);

    // Семь полей по 40 000 байт превышают предел. Убираем одно и дополняем ASCII до границы.
    assert_limit(&draft(definition.clone()), "BUSINESS_PROCESS_SIZE_LIMIT");
    definition["nodes"][7]["title"] = json!([{"type": "text", "text": "a"}]);
    let len = serde_json::to_vec(&draft(definition.clone()))
        .unwrap()
        .len();
    let missing = 256 * 1024 - len;
    definition["nodes"][8]["text"][0]["text"] =
        json!("🟢".repeat(missing / 4) + &"b".repeat(missing % 4 + 1));
    validate_for_execution(&draft(definition.clone()), Lang::Ru).unwrap();
    assert_eq!(
        serde_json::to_vec(&draft(definition.clone()))
            .unwrap()
            .len(),
        256 * 1024
    );

    let text = definition["nodes"][8]["text"][0]["text"].as_str().unwrap();
    definition["nodes"][8]["text"][0]["text"] = json!(format!("{text}b"));
    assert_limit(&draft(definition), "BUSINESS_PROCESS_SIZE_LIMIT");
}

#[test]
fn collects_independent_field_and_graph_issues_with_repair_addresses() {
    let bad_value =
        json!({"field": "unlimited", "operator": "gt", "value": {"type": "number", "value": 0}});
    let mut definition = branch();
    definition["startNodeId"] = Value::Null;
    definition["nodes"][1]["onFalse"] = Value::Null;
    definition["nodes"][1]["condition"] = json!({"type": "all", "conditions": [
        {"type": "compare", "comparison": bad_value},
        {"type": "compare", "comparison": {"field": "remaining_sessions", "operator": "eq", "value": null}},
    ]});
    definition["nodes"][2]["next"] = json!(node(100));
    definition["nodes"][3] = json!({"id": node(4), "type": "email_send", "next": node(4)});
    let (issues, published) = check_definition(&draft(definition.clone()), Lang::En);
    assert!(published.is_none());
    let targets: Vec<_> = issues.iter().map(|issue| &issue.target).collect();
    assert!(targets.contains(&&Target::Start {
        node_id: Some(node(1))
    }));
    for (id, output, code) in [
        (2, Output::OnFalse, "BUSINESS_PROCESS_INCOMPLETE"),
        (3, Output::Next, "BUSINESS_PROCESS_TRANSITION"),
        (4, Output::Next, "BUSINESS_PROCESS_CYCLE"),
    ] {
        assert!(issues.iter().any(|issue| issue.code == code
            && issue.target
                == Target::Output {
                    node_id: node(id),
                    output
                }));
    }
    for (id, path) in [
        (2, "condition.conditions[0].comparison.operator"),
        (2, "condition.conditions[0].comparison.value"),
        (2, "condition.conditions[1].comparison.value"),
        (4, "recipient"),
        (4, "subject"),
        (4, "text"),
    ] {
        assert!(targets.contains(&&Target::Field {
            node_id: node(id),
            path: path.into()
        }));
    }
    definition["startNodeId"] = json!(node(1));
    let (issues, _) = check_definition(&draft(definition), Lang::Ru);
    assert!(
        issues
            .iter()
            .any(|issue| issue.code == "BUSINESS_PROCESS_UNREACHABLE"
                && issue.target == Target::Node { node_id: node(4) })
    );
}
