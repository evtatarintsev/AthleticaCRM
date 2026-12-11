//! Совместимость публичного JSON с форматом определения и реестром домена.

use api::generated::models::{
    BusinessProcessCreateRequest, BusinessProcessDraftDefinition,
    BusinessProcessEditorCapabilitiesResponse, BusinessProcessLayout,
    BusinessProcessPreviewRequest, BusinessProcessPublishedDefinition,
    BusinessProcessSaveDraftRequest,
};
use api::support::from_json;
use athletica_core::errors::AppError;
use domain::business_processes::{DraftDefinition, Layout, PublishedDefinition, registry};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const START: &str = "01912345-0000-7000-8000-000000000001";
const GATE: &str = "01912345-0000-7000-8000-000000000002";
const EMAIL: &str = "01912345-0000-7000-8000-000000000003";
const END: &str = "01912345-0000-7000-8000-000000000004";

fn round_trip<D: DeserializeOwned + Serialize, A: DeserializeOwned + Serialize>(
    json: Value,
) -> serde_json::Result<()> {
    let domain: D = serde_json::from_value(json.clone())?;
    let canonical = serde_json::to_value(domain)?;
    let api: A = serde_json::from_value(json)?;
    assert_eq!(serde_json::to_value(api)?, canonical);
    Ok(())
}

#[test]
fn draft_commands_reject_positional_definitions() {
    assert_invalid_draft_commands(json!([1, "MembershipExpired", null, []]));
}

#[test]
fn draft_commands_reject_unknown_node_settings() {
    assert_invalid_draft_commands(json!({
        "schemaVersion": 1,
        "eventType": "MembershipExpired",
        "startNodeId": START,
        "nodes": [{"type": "start", "id": START, "unexpectedSetting": true}]
    }));
}

#[test]
fn draft_commands_require_string_enum_values() -> Result<(), AppError> {
    let definition = json!({
        "schemaVersion": 1,
        "eventType": "MembershipExpired",
        "startNodeId": GATE,
        "nodes": [{
            "type": "condition",
            "id": GATE,
            "condition": {"type": "compare", "comparison": {
                "field": "remaining_sessions",
                "operator": "eq",
                "value": {"type": "number", "value": 0}
            }}
        }]
    });
    from_json::<BusinessProcessSaveDraftRequest>(save_request(&definition))?;
    from_json::<BusinessProcessPreviewRequest>(preview_request(&definition))?;

    for comparison in [
        json!({"field": "term_position", "operator": "eq", "value": {"type": "term_position", "value": "EXPIRED"}}),
        json!({"field": null}),
    ] {
        let mut draft = definition.clone();
        draft["nodes"][0]["condition"]["comparison"] = comparison;
        from_json::<BusinessProcessSaveDraftRequest>(save_request(&draft))?;
        from_json::<BusinessProcessPreviewRequest>(preview_request(&draft))?;
    }

    let mut accepted = Vec::new();
    for (pointer, value) in [
        ("/eventType", json!({"MembershipExpired": null})),
        (
            "/nodes/0/condition/comparison/field",
            json!({"remaining_sessions": null}),
        ),
        (
            "/nodes/0/condition/comparison/operator",
            json!({"eq": null}),
        ),
        (
            "/nodes/0/condition/comparison/value",
            json!({"type": "term_position", "value": {"EXPIRED": null}}),
        ),
        ("/nodes/0/type", json!(1)),
    ] {
        let mut malformed = definition.clone();
        *malformed
            .pointer_mut(pointer)
            .expect("поле присутствует в определении") = value;
        assert!(serde_json::from_value::<DraftDefinition>(malformed.clone()).is_err());
        if !matches!(
            from_json::<BusinessProcessSaveDraftRequest>(save_request(&malformed)),
            Err(AppError::InvalidRequest(_))
        ) {
            accepted.push(("save-draft", pointer));
        }
        if !matches!(
            from_json::<BusinessProcessPreviewRequest>(preview_request(&malformed)),
            Err(AppError::InvalidRequest(_))
        ) {
            accepted.push(("preview", pointer));
        }
    }
    assert!(
        accepted.is_empty(),
        "некорректные поля приняты: {accepted:?}"
    );
    Ok(())
}

#[test]
fn create_requires_a_string_event_type() -> Result<(), AppError> {
    let mut request = json!({"name": "Проверка срока", "eventType": "MembershipExpired"});
    from_json::<BusinessProcessCreateRequest>(request.clone())?;
    request["eventType"] = json!({"MembershipExpired": null});
    assert!(matches!(
        from_json::<BusinessProcessCreateRequest>(request),
        Err(AppError::InvalidRequest(_))
    ));
    Ok(())
}

fn assert_invalid_draft_commands(definition: Value) {
    assert!(serde_json::from_value::<DraftDefinition>(definition.clone()).is_err());
    assert!(matches!(
        from_json::<BusinessProcessSaveDraftRequest>(save_request(&definition)),
        Err(AppError::InvalidRequest(_))
    ));
    assert!(matches!(
        from_json::<BusinessProcessPreviewRequest>(preview_request(&definition)),
        Err(AppError::InvalidRequest(_))
    ));
}

fn save_request(definition: &Value) -> Value {
    json!({
        "id": START, "name": "Проверка срока", "expectedDraftRevision": 1,
        "definition": definition, "layout": {"positions": {}}
    })
}

fn preview_request(definition: &Value) -> Value {
    json!({"definition": definition, "membershipId": END})
}

#[test]
fn layout_requires_node_uuid_keys() -> serde_json::Result<()> {
    let layout = json!({"positions": {"not-a-node": {"x": 0.0, "y": 0.0}}});
    assert!(serde_json::from_value::<Layout>(layout.clone()).is_err());
    assert!(serde_json::from_value::<BusinessProcessLayout>(layout).is_err());

    for key in [START.to_owned(), START.replace('-', "")] {
        let layout = json!({"positions": {key: {"x": 0.0, "y": 0.0}}});
        round_trip::<Layout, BusinessProcessLayout>(layout)?;
    }
    Ok(())
}

#[test]
fn editor_and_history_share_the_canonical_graph_format() -> serde_json::Result<()> {
    let mut definition = json!({
        "schemaVersion": 1,
        "eventType": "MembershipExpired",
        "startNodeId": START,
        "nodes": [
            {"type": "start", "id": START, "next": GATE},
            {"type": "condition", "id": GATE, "onTrue": EMAIL, "onFalse": END,
                "condition": {"type": "all", "conditions": [{"type": "any", "conditions": [
                    {"type": "compare", "comparison": {"field": "remaining_sessions",
                        "operator": "gt", "value": {"type": "number", "value": u32::MAX}}}
                ]}]}},
            {"type": "email_send", "id": EMAIL, "next": END,
                "recipient": {"type": "client_primary_email"}, "subject": [{"type": "text", "text": "CRM"}],
                "text": [{"type": "field", "field": "membership_name"}]},
            {"type": "end", "id": END}
        ]
    });
    round_trip::<PublishedDefinition, BusinessProcessPublishedDefinition>(definition.clone())?;

    let mut unsupported = definition.clone();
    unsupported["schemaVersion"] = json!(2);
    assert!(serde_json::from_value::<BusinessProcessDraftDefinition>(unsupported).is_err());

    definition["nodes"][2] =
        json!({"type": "email_send", "id": EMAIL, "recipient": {"type": "employee"}});
    round_trip::<DraftDefinition, BusinessProcessDraftDefinition>(definition)?;
    round_trip::<Layout, BusinessProcessLayout>(json!({
        "positions": {START: {"x": 1.5, "y": -2.0}},
        "viewport": {"x": 16.0, "y": 2.0, "zoom": 0.75}
    }))
}

#[test]
fn editor_capabilities_match_the_public_response() -> serde_json::Result<()> {
    let capabilities = registry::for_event(registry::EVENTS[0]);
    let json = json!({"events": registry::EVENTS, "selectedEvent": capabilities});
    let api: BusinessProcessEditorCapabilitiesResponse = serde_json::from_value(json.clone())?;
    assert_eq!(serde_json::to_value(api)?, json);
    assert_eq!(
        json["selectedEvent"]["comparisonFields"][2],
        json!({"field": "remaining_sessions", "valueType": "number", "operators": ["eq", "ne", "lt", "le", "gt", "ge"]})
    );
    assert_eq!(
        json["selectedEvent"]["emailRecipients"],
        json!(["client_primary_email", "employee", "issuer"])
    );
    Ok(())
}
