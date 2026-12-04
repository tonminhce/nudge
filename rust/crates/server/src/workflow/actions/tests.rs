use std::collections::HashMap;

use serde_json::{json, Value};

use super::action_type::{WorkflowActionType, ALL_WORKFLOW_ACTION_TYPES};
use super::email_document::{
    is_canonical_email_document, is_valid_email_document, EMAIL_DOCUMENT_SCHEMA_VERSION,
};
use super::error::WorkflowStepExecutorErrorCode;
use super::exec::{
    ai_agent_input, ai_agent_no_prompt_message, ai_agent_plan,
    build_create_calendar_event_step_log, build_step_execution_key, calendar_event_input,
    calendar_event_plan, calendar_invalid_attendees_message, calendar_missing_scopes_message,
    calendar_scopes_error, calendar_time_zone_message, chat_message_id, chat_message_output,
    chat_message_records, chat_thread_id, classify_duplicate_option_message,
    classify_duplicate_question_message, classify_input, classify_missing_instructions_message,
    classify_no_options_message, classify_plan, classify_question_type_message,
    classify_score_levels_message, code_step_plan, compute_workflow_duration_in_ms,
    disabled_driver_message, is_iso_calendar_date, is_iso_offset_date_time,
    is_valid_calendar_time_zone, is_wait_event_name, iso_from_epoch_ms, least_loaded_index,
    logic_function_not_found_message, logic_function_step_plan, missing_create_event_scopes,
    order_records_by_id, pick_default_calendar_account, pick_record_plan, record_id_text,
    resolve_conversation_thread_key, round_robin_index, send_chat_message_plan,
    wait_for_event_action_output, AiAgentPersona, AiAgentPlan, CalendarChannelAccount,
    CalendarEventPlan, CalendarToolOutput, ClassifyEvaluationQuestion, ClassifyPlan,
    DisabledDriverCall, PickRecordPlan, AI_AGENT_AUTO_MODEL_ID,
    AI_AGENT_GENERATE_CONVERSATION_MESSAGE, AI_AGENT_INLINE_CONFIG_MESSAGE,
    AI_AGENT_NOT_AN_AGENT_ACTION, AI_AGENT_RECIPIENT_MESSAGE, AI_AGENT_SCOPE_REPEATED_MESSAGE,
    CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE, CALENDAR_ALL_DAY_DATE_ORDER_MESSAGE,
    CALENDAR_ALL_DAY_DATE_SHAPE_MESSAGE, CALENDAR_DATE_TIME_ORDER_MESSAGE,
    CALENDAR_DATE_TIME_SHAPE_MESSAGE, CALENDAR_DEFAULT_TIME_ZONE, CALENDAR_NOT_A_CALENDAR_ACTION,
    CALENDAR_TITLE_REQUIRED_MESSAGE, CHAT_CONVERSATION_KEY_REQUIRED_MESSAGE,
    CHAT_NOT_A_CHAT_ACTION, CHAT_RECIPIENT_NOT_MEMBER_MESSAGE, CHAT_TEXT_REQUIRED_MESSAGE,
    CLASSIFY_NOT_A_CLASSIFY_ACTION, CLASSIFY_NO_QUESTION_MESSAGE,
    CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE, CODE_NOT_A_CODE_ACTION, CODE_WITHOUT_SOURCE_MESSAGE,
    CONVERSATION_SCOPE_RUN, DURATION_NON_NEGATIVE_MESSAGE, DURATION_ONE_YEAR_MESSAGE,
    GOOGLE_CALENDAR_EVENTS_SCOPE, INVALID_JS_DATE, LOAD_BALANCED_STRATEGY,
    LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE, LOGIC_FUNCTION_NOT_A_LOGIC_FUNCTION_ACTION,
    LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE, MICROSOFT_CALENDARS_READ_WRITE_SCOPE,
    PICK_INVALID_INPUT_MESSAGE, PICK_NOT_A_PICK_ACTION, PICK_NO_CANDIDATES_MESSAGE,
    ROUND_ROBIN_STRATEGY, WAIT_EVENT_SUFFIXES, WAIT_NOT_A_WAIT_ACTION,
    WAIT_UNRESOLVED_RECORD_MESSAGE,
};
use super::settings::*;

const STEP_ID: &str = "8d5a0b6c-3f1e-4e4a-9a3b-2f6d1c0e7a11";
const OTHER_ID: &str = "2b7c4e1a-5d3f-4a8b-9c6e-1f0a2d3b4c5e";
const BODY_ISSUE: &str = "must be a serialized email document";

fn serialisable_input(input: Value) -> Value {
    settings_with(input, None)
}

fn settings_with(input: Value, extra: Option<Value>) -> Value {
    let mut settings = json!({
        "input": input,
        "outputSchema": {},
        "errorHandlingOptions": {
            "retryOnFailure": { "value": 0 },
            "continueOnFailure": { "value": false }
        }
    });
    if let Some(Value::Object(extra)) = extra {
        if let Value::Object(target) = &mut settings {
            for (key, value) in extra {
                target.insert(key, value);
            }
        }
    }
    settings
}

fn step(kind: &str, name: &str, input: Value) -> Value {
    json!({
        "id": STEP_ID,
        "name": name,
        "type": kind,
        "valid": true,
        "nextStepIds": [OTHER_ID],
        "settings": serialisable_input(input)
    })
}

fn issues_of(step: &Value) -> Vec<StepValidationIssue> {
    validate_steps_params(&json!([step]))
}

fn messages_of(step: &Value) -> Vec<String> {
    issues_of(step)
        .iter()
        .map(|issue| issue.message.clone())
        .collect()
}

fn assert_only(step: &Value, code: &str, message: &str) {
    let issues = issues_of(step);
    assert_eq!(issues.len(), 1, "expected one issue, got {issues:?}");
    assert_eq!(issues[0].code, code);
    assert_eq!(issues[0].step_id.as_deref(), Some(STEP_ID));
    assert_eq!(issues[0].message, message);
}

fn assert_names(step: &Value, needle: &str) -> Vec<String> {
    let messages = messages_of(step);
    assert!(
        messages.iter().any(|message| message.contains(needle)),
        "no message contains {needle:?} in {messages:?}"
    );
    messages
}

fn assert_accepted(step: &Value) {
    assert_eq!(issues_of(step), Vec::new(), "unexpected issues for {step}");
}

fn body_document(version: bool) -> Value {
    let content = json!([
        { "type": "paragraph", "content": [{ "type": "text", "text": "Hi" }] }
    ]);
    if version {
        json!({
            "type": "doc",
            "attrs": { "schemaVersion": EMAIL_DOCUMENT_SCHEMA_VERSION },
            "content": content
        })
    } else {
        json!({ "type": "doc", "content": content })
    }
}

fn email_input(body: Value) -> Value {
    json!({
        "connectedAccountId": "",
        "recipients": { "to": "ada@example.com" },
        "body": body
    })
}

fn code_input() -> Value {
    json!({
        "code": "export const main = async (params: { a: string }) => ({ a: params.a });",
        "logicFunctionInput": {}
    })
}

fn record_input() -> Value {
    json!({ "objectName": "company", "objectRecord": { "name": "Acme" } })
}

fn update_input() -> Value {
    json!({
        "objectName": "company",
        "objectRecordId": "{{trigger.id}}",
        "objectRecord": { "name": "Acme" },
        "fieldsToUpdate": ["name"]
    })
}

fn filter_input() -> Value {
    json!({
        "stepFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }],
        "stepFilters": [{
            "id": "filter-1",
            "type": "TEXT",
            "stepOutputKey": "trigger",
            "operand": "IS",
            "value": "Acme",
            "stepFilterGroupId": "group-1"
        }]
    })
}

fn reference(step: &Value, key: &str, value: Value) -> Value {
    let mut mutated = step.clone();
    if let Some(input) = mutated
        .get_mut("settings")
        .and_then(Value::as_object_mut)
        .and_then(|settings| settings.get_mut("input"))
        .and_then(Value::as_object_mut)
    {
        input.insert(key.to_string(), value);
    }
    mutated
}

fn without_reference(step: &Value, key: &str) -> Value {
    let mut mutated = step.clone();
    if let Some(input) = mutated
        .get_mut("settings")
        .and_then(Value::as_object_mut)
        .and_then(|settings| settings.get_mut("input"))
        .and_then(Value::as_object_mut)
    {
        input.remove(key);
    }
    mutated
}

fn without_step_key(step: &Value, key: &str) -> Value {
    let mut mutated = step.clone();
    if let Some(map) = mutated.as_object_mut() {
        map.remove(key);
    }
    mutated
}

fn without_settings_key(step: &Value, key: &str) -> Value {
    let mut mutated = step.clone();
    if let Some(settings) = mutated.get_mut("settings").and_then(Value::as_object_mut) {
        settings.remove(key);
    }
    mutated
}

#[test]
fn every_action_type_name_round_trips() {
    assert_eq!(WORKFLOW_ACTION_TYPE_NAMES.len(), 23);
    for name in WORKFLOW_ACTION_TYPE_NAMES {
        let parsed = WorkflowActionType::parse(name);
        assert!(parsed.is_some(), "{name} is not parseable");
        assert_eq!(parsed.expect("parsed").as_str(), name);
        assert!(
            ALL_WORKFLOW_ACTION_TYPES.contains(&parsed.expect("parsed")),
            "{name} is missing from the action list"
        );
    }
    assert_eq!(ALL_WORKFLOW_ACTION_TYPES.len(), 23);
    assert!(WorkflowActionType::parse("NOT_A_REAL_ACTION").is_none());
    assert!(WorkflowActionType::parse("send_email").is_none());
}

#[test]
fn the_action_capability_flags_match_the_reference() {
    assert_eq!(
        WorkflowActionType::parse("SEND_CHAT_MESSAGE")
            .expect("parsed")
            .feature_flag_key(),
        Some("IS_AI_CHAT_INBOX_ENABLED")
    );
    assert_eq!(
        WorkflowActionType::parse("MCP_TOOL")
            .expect("parsed")
            .feature_flag_key(),
        Some("IS_MCP_SERVERS_ENABLED")
    );
    assert_eq!(
        WorkflowActionType::parse("SEND_EMAIL")
            .expect("parsed")
            .permission_flag(),
        Some("SEND_EMAIL_TOOL")
    );
    assert_eq!(
        WorkflowActionType::parse("CREATE_CALENDAR_EVENT")
            .expect("parsed")
            .permission_flag(),
        Some("CREATE_CALENDAR_EVENT_TOOL")
    );
    assert_eq!(
        WorkflowActionType::parse("CODE")
            .expect("parsed")
            .permission_flag(),
        None
    );
    assert!(WorkflowActionType::parse("CREATE_RECORD")
        .expect("parsed")
        .is_record_crud());
    assert!(WorkflowActionType::parse("FIND_RECORDS")
        .expect("parsed")
        .reads_records());
    assert!(!WorkflowActionType::parse("FILTER")
        .expect("parsed")
        .is_record_crud());
    for name in ["FORM", "DELAY", "WAIT_FOR_EVENT"] {
        assert!(
            WorkflowActionType::parse(name)
                .expect("parsed")
                .suspends_the_run(),
            "{name} must suspend the run"
        );
    }
    for name in ["AI_AGENT", "CLASSIFY"] {
        assert!(
            WorkflowActionType::parse(name)
                .expect("parsed")
                .needs_a_model_provider(),
            "{name} must need a model provider"
        );
    }
}

#[test]
fn a_valid_step_of_every_action_type_is_accepted() {
    let fixtures = [
        step("CODE", "Code step", code_input()),
        step(
            "LOGIC_FUNCTION",
            "Logic function step",
            json!({ "logicFunctionId": STEP_ID, "logicFunctionInput": {} }),
        ),
        step(
            "MCP_TOOL",
            "MCP step",
            json!({ "mcpServerId": "server-1", "toolName": "search", "toolInput": {} }),
        ),
        step(
            "SEND_EMAIL",
            "Send email",
            email_input(json!(body_document(true).to_string())),
        ),
        step(
            "DRAFT_EMAIL",
            "Draft email",
            email_input(json!(body_document(false).to_string())),
        ),
        step(
            "SEND_CHAT_MESSAGE",
            "Chat step",
            json!({
                "workspaceMemberId": STEP_ID,
                "title": "Weekly digest",
                "text": "Hello",
                "toolCall": { "toolName": "updateRecord", "arguments": { "name": "Acme" } },
                "conversation": { "scope": "RUN" }
            }),
        ),
        step(
            "CREATE_CALENDAR_EVENT",
            "Calendar step",
            json!({
                "connectedAccountId": "account-1",
                "title": "Kickoff",
                "startsAt": "2026-12-03T09:00:00.000Z",
                "endsAt": "2026-12-03T09:30:00.000Z",
                "isFullDay": false,
                "sendInvitations": false,
                "addConferencing": false
            }),
        ),
        step("CREATE_RECORD", "Create record", record_input()),
        step("UPDATE_RECORD", "Update record", update_input()),
        step(
            "DELETE_RECORD",
            "Delete record",
            json!({ "objectName": "company", "objectRecordId": "{{trigger.id}}" }),
        ),
        step("UPSERT_RECORD", "Upsert record", record_input()),
        step(
            "FIND_RECORDS",
            "Find records",
            json!({
                "objectName": "company",
                "limit": 10,
                "offset": 0,
                "filter": {
                    "recordFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }],
                    "recordFilters": [{
                        "fieldMetadataId": "field-1",
                        "operand": "IS",
                        "value": "Acme",
                        "recordFilterGroupId": "group-1"
                    }]
                },
                "orderBy": {
                    "recordSorts": [{ "fieldMetadataId": "field-1", "direction": "ASC" }]
                }
            }),
        ),
        step(
            "PICK_RECORD",
            "Pick record",
            json!({
                "objectName": "company",
                "strategy": "RANDOM",
                "recordIds": [STEP_ID, OTHER_ID]
            }),
        ),
        step(
            "FORM",
            "Form step",
            json!([{ "id": "field-1", "name": "reason", "label": "Reason", "type": "TEXT" }]),
        ),
        step("FILTER", "Filter step", filter_input()),
        step(
            "IF_ELSE",
            "If else step",
            json!({
                "stepFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }],
                "stepFilters": [],
                "branches": [
                    { "id": "branch-true", "nextStepIds": [STEP_ID], "filterGroupId": "group-1" },
                    { "id": "branch-false", "nextStepIds": [] }
                ]
            }),
        ),
        step(
            "HTTP_REQUEST",
            "HTTP step",
            json!({
                "url": "https://example.com/hooks",
                "method": "POST",
                "headers": { "Content-Type": "application/json" },
                "body": { "name": "Acme", "count": 3, "flag": true, "empty": null, "list": [1, "two"] }
            }),
        ),
        step(
            "AI_AGENT",
            "Agent step",
            json!({
                "agentId": "agent-1",
                "prompt": "Summarise the record",
                "responseFormat": { "type": "text" },
                "modelConfiguration": { "webSearch": { "enabled": true } },
                "scope": { "canReadAllObjectRecords": true },
                "conversation": { "scope": "KEY", "key": "thread-1" }
            }),
        ),
        step(
            "CLASSIFY",
            "Classify step",
            json!({
                "state": "{{trigger.properties.after.description}}",
                "questions": [{
                    "id": STEP_ID,
                    "name": "intent",
                    "type": "choice",
                    "instructions": "Pick the intent",
                    "criteria": [{ "id": OTHER_ID, "name": "support", "description": "Needs help" }]
                }]
            }),
        ),
        step(
            "ITERATOR",
            "Iterator step",
            json!({
                "items": [1, 2, 3],
                "initialLoopStepIds": [STEP_ID],
                "shouldContinueOnIterationFailure": true
            }),
        ),
        step(
            "DELAY",
            "Delay step",
            json!({ "delayType": "DURATION", "duration": { "days": 1, "hours": "{{trigger.hours}}" } }),
        ),
        step(
            "WAIT_FOR_EVENT",
            "Wait step",
            json!({
                "eventName": "company.updated",
                "recordId": null,
                "updatedFields": null,
                "timeout": null
            }),
        ),
        step("EMPTY", "Empty step", json!({})),
    ];
    assert_eq!(fixtures.len(), 23);
    for fixture in &fixtures {
        assert_accepted(fixture);
    }
}

#[test]
fn an_unknown_action_type_is_a_bad_discriminator() {
    let mut unknown = step("CODE", "Code step", code_input());
    unknown["type"] = json!("NOT_A_REAL_ACTION");
    let messages = assert_names(&unknown, "Invalid discriminator value");
    assert_eq!(
        messages.len(),
        1,
        "only the discriminator is reported: {messages:?}"
    );
    assert_names(&unknown, "'NOT_A_REAL_ACTION'");
    assert_names(&unknown, "'CODE'");
    assert_names(&unknown, "'WAIT_FOR_EVENT'");
}

#[test]
fn a_missing_step_type_is_reported() {
    let mut missing = step("CODE", "Code step", code_input());
    missing.as_object_mut().expect("object").remove("type");
    assert_names(&missing, "Invalid discriminator value");
    assert_names(&missing, "received 'undefined'");
}

#[test]
fn step_level_fields_are_required_and_typed() {
    let base = step("CODE", "Code step", code_input());

    let mut no_valid = without_step_key(&base, "valid");
    assert_only(
        &no_valid,
        "INVALID_STEP_PARAMS",
        "Step \"Code step\" configuration is invalid - valid: Invalid input: expected boolean, received undefined. Ensure the field \"valid\" exists at the correct nesting level in the step object (not inside \"input\").",
    );
    no_valid["valid"] = json!("true");
    assert_names(
        &no_valid,
        "valid: Invalid input: expected boolean, received string",
    );

    let mut no_name = without_step_key(&base, "name");
    assert_names(
        &no_name,
        "name: Invalid input: expected string, received undefined",
    );
    no_name["name"] = json!(42);
    assert_names(
        &no_name,
        "name: Invalid input: expected string, received number",
    );

    let mut no_id = without_step_key(&base, "id");
    assert_names(
        &no_id,
        "id: Invalid input: expected string, received undefined",
    );
    no_id["id"] = json!("not-a-uuid");
    assert_names(&no_id, "id: Invalid UUID");
    no_id["id"] = json!("8d5a0b6c-3f1e-4e4a-9a3b-2f6d1c0e7a1z");
    assert_names(&no_id, "id: Invalid UUID");

    let mut bad_next = base.clone();
    bad_next["nextStepIds"] = json!([STEP_ID, "nope"]);
    assert_names(&bad_next, "nextStepIds.1: Invalid UUID");
    bad_next["nextStepIds"] = json!("");
    assert_names(
        &bad_next,
        "nextStepIds: Invalid input: expected array, received string",
    );
}

#[test]
fn next_step_ids_may_be_null() {
    let mut nullable = step("CODE", "Code step", code_input());
    nullable["nextStepIds"] = Value::Null;
    assert_accepted(&nullable);
}

#[test]
fn position_axes_must_be_numbers() {
    let mut step_with = step("CODE", "Code step", code_input());
    step_with["position"] = json!({ "x": 12, "y": 40 });
    assert_accepted(&step_with);
    step_with["position"] = Value::Null;
    assert_accepted(&step_with);
    step_with["position"] = json!({ "x": "12" });
    assert_names(
        &step_with,
        "position.x: Invalid input: expected number, received string",
    );
    assert_names(
        &step_with,
        "position.y: Invalid input: expected number, received undefined",
    );
}

#[test]
fn settings_and_its_shared_children_are_required() {
    let mut no_settings = without_step_key(&step("CODE", "Code step", code_input()), "settings");
    assert_names(
        &no_settings,
        "settings: Invalid input: expected object, received undefined",
    );
    no_settings["settings"] = json!("settings");
    assert_names(
        &no_settings,
        "settings: Invalid input: expected object, received string",
    );

    let base = step("CODE", "Code step", code_input());
    let no_output_schema = without_settings_key(&base, "outputSchema");
    assert_names(
        &no_output_schema,
        "settings.outputSchema: Invalid input: expected object, received undefined",
    );
    let mut string_output_schema = base.clone();
    string_output_schema["settings"]["outputSchema"] = json!("{}");
    assert_names(
        &string_output_schema,
        "settings.outputSchema: Invalid input: expected object, received string",
    );

    let no_error_options = without_settings_key(&base, "errorHandlingOptions");
    assert_names(
        &no_error_options,
        "settings.errorHandlingOptions: Invalid input: expected object, received undefined",
    );
}

#[test]
fn retry_attempts_precede_a_boolean_and_are_bounded() {
    let base = step("CODE", "Code step", code_input());
    assert!(
        matches!(
            base["settings"]["errorHandlingOptions"]["retryOnFailure"]["value"],
            Value::Number(_)
        ),
        "the fixture carries a numeric retry value"
    );

    let mut boolean_retry = base.clone();
    boolean_retry["settings"]["errorHandlingOptions"]["retryOnFailure"]["value"] = json!(true);
    assert_accepted(&boolean_retry);

    for (value, needle) in [
        (json!(4), "Too big: number must be <= 3"),
        (json!(-1), "Too small: number must be >= 0"),
        (json!(1.5), "Invalid input: expected int, received 1.5"),
        (
            json!("2"),
            "retryOnFailure.value: Invalid input: expected number, received string",
        ),
    ] {
        let mut mutated = base.clone();
        mutated["settings"]["errorHandlingOptions"]["retryOnFailure"]["value"] = value.clone();
        assert_names(&mutated, needle);
    }

    let mut missing_retry = without_settings_key(&base, "errorHandlingOptions");
    missing_retry["settings"]["errorHandlingOptions"] =
        json!({ "continueOnFailure": { "value": false } });
    assert_names(
        &missing_retry,
        "errorHandlingOptions.retryOnFailure: Invalid input: expected object, received undefined",
    );

    let mut bad_continue = base.clone();
    bad_continue["settings"]["errorHandlingOptions"]["continueOnFailure"]["value"] = json!("no");
    assert_names(
        &bad_continue,
        "continueOnFailure.value: Invalid input: expected boolean, received string",
    );
}

#[test]
fn create_and_upsert_record_reject_fields_to_update() {
    for kind in ["CREATE_RECORD", "UPSERT_RECORD"] {
        for fields in [json!(["name"]), json!([])] {
            let mutated = reference(
                &step(kind, "Record step", record_input()),
                "fieldsToUpdate",
                fields,
            );
            assert_only(
                &mutated,
                "INVALID_STEP_PARAMS",
                "Step \"Record step\" configuration is invalid - settings.input: Unrecognized key: \"fieldsToUpdate\"",
            );
        }
        assert_accepted(&step(kind, "Record step", record_input()));
    }
}

#[test]
fn record_steps_report_every_unrecognized_key() {
    let mut mutated = step("CREATE_RECORD", "Record step", record_input());
    mutated["settings"]["input"]["objectName"] = json!("company");
    mutated["settings"]["input"]
        .as_object_mut()
        .expect("object")
        .insert("extraA".to_string(), json!(1));
    mutated["settings"]["input"]
        .as_object_mut()
        .expect("object")
        .insert("extraB".to_string(), json!(2));
    assert_only(
        &mutated,
        "INVALID_STEP_PARAMS",
        "Step \"Record step\" configuration is invalid - settings.input: Unrecognized keys: \"extraA\", \"extraB\"",
    );
}

#[test]
fn record_steps_require_their_identity_fields() {
    let missing_name = without_reference(
        &step("CREATE_RECORD", "Create step", record_input()),
        "objectName",
    );
    assert_names(
        &missing_name,
        "settings.input.objectName: Invalid input: expected string, received undefined",
    );
    let mut string_record = reference(
        &step("CREATE_RECORD", "Create step", record_input()),
        "objectRecord",
        json!("Acme"),
    );
    string_record["settings"]["input"]["objectRecord"] = json!("Acme");
    assert_names(
        &string_record,
        "settings.input.objectRecord: Invalid input: expected record, received string",
    );

    let delete = step(
        "DELETE_RECORD",
        "Delete record",
        json!({ "objectName": "company", "objectRecordId": "{{trigger.id}}" }),
    );
    assert_accepted(&delete);
    let missing_target = without_reference(&delete, "objectRecordId");
    assert_names(
        &missing_target,
        "settings.input.objectRecordId: Invalid input: expected string, received undefined",
    );
    let untyped_target = reference(&delete, "objectRecordId", json!(42));
    assert_names(
        &untyped_target,
        "settings.input.objectRecordId: Invalid input: expected string, received number",
    );
}

#[test]
fn update_record_without_a_field_to_update_is_blocked_on_its_own() {
    let empty = reference(
        &step("UPDATE_RECORD", "Update record", update_input()),
        "fieldsToUpdate",
        json!([]),
    );
    assert_only(
        &empty,
        "UPDATE_RECORD_MISSING_FIELDS_TO_UPDATE",
        "Step \"Update record\" has no field to update: list the fields to write in settings.input.fieldsToUpdate, with their values in objectRecord.",
    );
    assert_accepted(&step("UPDATE_RECORD", "Update record", update_input()));

    let mut non_string = reference(
        &step("UPDATE_RECORD", "Update record", update_input()),
        "fieldsToUpdate",
        json!(["name", 4]),
    );
    non_string["settings"]["input"]["fieldsToUpdate"] = json!(["name", 4]);
    assert_names(
        &non_string,
        "fieldsToUpdate.1: Invalid input: expected string, received number",
    );
}

#[test]
fn the_email_body_must_be_a_serialized_document() {
    for kind in ["SEND_EMAIL", "DRAFT_EMAIL"] {
        let label = if kind == "SEND_EMAIL" {
            "Send email"
        } else {
            "Draft email"
        };
        assert_accepted(&step(
            kind,
            label,
            email_input(json!(body_document(true).to_string())),
        ));
        assert_accepted(&step(
            kind,
            label,
            email_input(json!(body_document(false).to_string())),
        ));
        assert_accepted(&step(kind, label, email_input(json!(""))));
        assert_accepted(&step(kind, label, email_input(json!("  "))));

        for body in [
            json!("<p>Hi</p>"),
            json!("Hi {{trigger.name}},\n\nThanks"),
            json!("[1,2,3]"),
            json!("{\"type\":\"doc\""),
            json!(serde_json::to_string(&json!({
                "type": "doc",
                "content": [{ "type": "sparkles", "attrs": {} }]
            }))
            .expect("serialised")),
        ] {
            let mutated = step(kind, label, email_input(body));
            let messages = assert_names(&mutated, BODY_ISSUE);
            assert_eq!(messages.len(), 1, "one body issue: {messages:?}");
            assert_only(
                &mutated,
                "INVALID_STEP_PARAMS",
                &format!("Step \"{label}\" configuration is invalid - {EMAIL_BODY_ISSUE_SUFFIX}"),
            );
        }

        let mut not_a_string = step(kind, label, email_input(json!({ "type": "doc" })));
        not_a_string["settings"]["input"]["body"] = json!({ "type": "doc" });
        assert_names(
            &not_a_string,
            "settings.input.body: Invalid input: expected string, received object",
        );
        assert!(
            !messages_of(&not_a_string)
                .iter()
                .any(|message| message.contains(BODY_ISSUE)),
            "the schema issue wins over the body rule: {:?}",
            messages_of(&not_a_string)
        );
    }
}

#[test]
fn the_email_recipients_and_files_keep_the_reference_shapes() {
    let base = step(
        "SEND_EMAIL",
        "Send email",
        email_input(json!(body_document(true).to_string())),
    );
    assert_accepted(&base);

    let missing_recipients = without_reference(&base, "recipients");
    assert_names(
        &missing_recipients,
        "settings.input.recipients: Invalid input: expected object, received undefined",
    );
    let mut numeric_to = reference(&base, "recipients", json!({ "to": 42 }));
    numeric_to["settings"]["input"]["recipients"] = json!({ "to": 42 });
    assert_names(
        &numeric_to,
        "recipients.to: Invalid input: expected string, received number",
    );

    let file = json!({
        "id": STEP_ID,
        "name": "deck.pdf",
        "size": 1024,
        "type": "application/pdf",
        "createdAt": "2026-12-02T10:00:00.000Z"
    });
    assert_accepted(&reference(&base, "files", json!([file.clone()])));
    assert_accepted(&reference(&base, "files", json!(["{{step-1.files}}"])));
    let plain_string = reference(&base, "files", json!(["deck.pdf"]));
    let messages = messages_of(&plain_string);
    assert!(
        messages
            .iter()
            .any(|message| message.contains("expected string matching /^{{[^{}]+}}$/")),
        "a plain file name is rejected as a variable reference: {messages:?}"
    );
    let mut missing_name = reference(
        &base,
        "files",
        json!([{ "id": STEP_ID, "size": 1, "type": "text/plain", "createdAt": "2026-12-02T10:00:00.000Z" }]),
    );
    missing_name["settings"]["input"]["files"] = json!([{ "id": STEP_ID, "size": 1, "type": "text/plain", "createdAt": "2026-12-02T10:00:00.000Z" }]);
    assert_names(
        &missing_name,
        "files.0.name: Invalid input: expected string, received undefined",
    );
    let not_an_array = reference(&base, "files", json!("deck.pdf"));
    assert_names(
        &not_an_array,
        "settings.input.files: Invalid input: expected array, received string",
    );
}

#[test]
fn a_code_step_needs_a_source_or_a_legacy_function() {
    let base = step("CODE", "Code step", code_input());
    assert_accepted(&base);
    assert_only(
        &reference(&base, "code", json!("")),
        "INVALID_STEP_PARAMS",
        "Step \"Code step\" configuration is invalid - settings.input: A CODE step needs a non-empty `code` (or, for legacy steps, a `logicFunctionId`).",
    );
    assert_names(
        &reference(&base, "code", Value::Null),
        "settings.input.code: Invalid input: expected string, received null",
    );
    let legacy = reference(
        &without_reference(&base, "code"),
        "logicFunctionId",
        json!("function-1"),
    );
    assert_accepted(&legacy);
    assert_only(
        &without_reference(&base, "code"),
        "INVALID_STEP_PARAMS",
        "Step \"Code step\" configuration is invalid - settings.input: A CODE step needs a non-empty `code` (or, for legacy steps, a `logicFunctionId`).",
    );
    assert_names(
        &reference(&base, "logicFunctionInput", json!("input")),
        "settings.input.logicFunctionInput: Invalid input: expected record, received string",
    );
    assert_names(
        &reference(&base, "code", json!(42)),
        "settings.input.code: Invalid input: expected string, received number",
    );
    let missing_input = without_reference(&base, "logicFunctionInput");
    assert_names(
        &missing_input,
        "settings.input.logicFunctionInput: Invalid input: expected record, received undefined",
    );
}

#[test]
fn a_code_source_is_length_bounded() {
    let base = step("CODE", "Code step", code_input());
    assert_eq!(CODE_STEP_SOURCE_MAX_LENGTH, 256_000);
    let at_limit = "a".repeat(CODE_STEP_SOURCE_MAX_LENGTH);
    assert_accepted(&reference(&base, "code", json!(at_limit)));
    let over_limit = "a".repeat(CODE_STEP_SOURCE_MAX_LENGTH + 1);
    assert_names(
        &reference(&base, "code", json!(over_limit)),
        "settings.input.code: Too big: string must be at most 256000 character(s)",
    );
}

#[test]
fn pick_record_requires_load_balance_for_the_load_balanced_strategy() {
    let base = step(
        "PICK_RECORD",
        "Pick record",
        json!({
            "objectName": "company",
            "strategy": "RANDOM",
            "recordIds": [STEP_ID]
        }),
    );
    assert_accepted(&base);

    let mut load_balanced = reference(&base, "strategy", json!("LOAD_BALANCED"));
    load_balanced["settings"]["input"]["loadBalance"] =
        json!({ "objectNameSingular": "company", "fieldName": "domain" });
    assert_accepted(&load_balanced);

    let missing = reference(&base, "strategy", json!("LOAD_BALANCED"));
    assert_only(
        &missing,
        "INVALID_STEP_PARAMS",
        "Step \"Pick record\" configuration is invalid - settings.input.loadBalance: loadBalance is required when strategy is LOAD_BALANCED",
    );

    let mut partial = reference(&base, "strategy", json!("LOAD_BALANCED"));
    partial["settings"]["input"]["loadBalance"] = json!({ "objectNameSingular": "company" });
    assert_names(
        &partial,
        "loadBalance.fieldName: Invalid input: expected string, received undefined",
    );

    let bad_strategy = reference(&base, "strategy", json!("ROUND"));
    assert_names(
        &bad_strategy,
        "settings.input.strategy: Invalid option: expected one of \"RANDOM\" | \"ROUND_ROBIN\" | \"LOAD_BALANCED\"",
    );
    let missing_ids = without_reference(&base, "recordIds");
    assert_names(
        &missing_ids,
        "settings.input.recordIds: Invalid input: expected array, received undefined",
    );
}

#[test]
fn find_records_bounds_its_pagination_and_filter_shapes() {
    let base = step(
        "FIND_RECORDS",
        "Find records",
        json!({
            "objectName": "company",
            "limit": 10,
            "offset": 0,
            "filter": {
                "recordFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }],
                "recordFilters": [{
                    "fieldMetadataId": "field-1",
                    "operand": "IS",
                    "value": "Acme",
                    "recordFilterGroupId": "group-1"
                }]
            },
            "orderBy": { "recordSorts": [{ "fieldMetadataId": "field-1", "direction": "ASC" }] }
        }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(&base, "limit", json!("{{trigger.limit}}")));
    assert_accepted(&reference(&base, "offset", json!(5)));

    assert_names(
        &reference(&base, "offset", json!(1.5)),
        "settings.input.offset: Invalid input: expected int, received 1.5",
    );
    assert_names(
        &reference(&base, "offset", json!(-1)),
        "settings.input.offset: Too small: number must be >= 0",
    );
    assert_names(
        &reference(&base, "offset", json!("5")),
        "settings.input.offset: Expected a workflow variable reference like {{stepId.path}}",
    );
    assert_accepted(&reference(&base, "offset", json!("{{trigger.offset}}")));
    let bad_operand = json!({
        "objectName": "company",
        "filter": {
            "recordFilters": [{ "fieldMetadataId": "field-1", "operand": "EQUALS", "value": "x" }]
        }
    });
    assert_names(
        &step("FIND_RECORDS", "Find records", bad_operand.clone()),
        "recordFilters.0.operand: Invalid option: expected one of \"IS\"",
    );
    let deprecated_operand = json!({
        "objectName": "company",
        "filter": {
            "recordFilters": [{ "fieldMetadataId": "field-1", "operand": "isNotEmpty", "value": "x" }]
        }
    });
    assert_names(
        &step("FIND_RECORDS", "Find records", deprecated_operand),
        "recordFilters.0.operand: Invalid option",
    );
    let bad_group_operator = json!({
        "objectName": "company",
        "filter": { "recordFilterGroups": [{ "id": "group-1", "logicalOperator": "NOT" }] }
    });
    assert_names(
        &step("FIND_RECORDS", "Find records", bad_group_operator),
        "recordFilterGroups.0.logicalOperator: Invalid option: expected one of \"AND\" | \"OR\"",
    );
    let bad_sort = json!({
        "objectName": "company",
        "orderBy": { "recordSorts": [{ "fieldMetadataId": "field-1", "direction": "UP" }] }
    });
    assert_names(
        &step("FIND_RECORDS", "Find records", bad_sort),
        "recordSorts.0.direction: Invalid option",
    );
    let mut stray_order_key = base.clone();
    stray_order_key["settings"]["input"]["orderBy"]["other"] = json!(1);
    assert_names(&stray_order_key, "orderBy: Unrecognized key: \"other\"");
    let missing_object = without_reference(&base, "objectName");
    assert_names(
        &missing_object,
        "settings.input.objectName: Invalid input: expected string, received undefined",
    );
}

#[test]
fn filter_and_if_else_steps_share_the_step_filter_shape() {
    let filter = step("FILTER", "Filter step", filter_input());
    assert_accepted(&filter);

    let missing_groups = without_reference(&filter, "stepFilterGroups");
    assert_names(
        &missing_groups,
        "settings.input.stepFilterGroups: Invalid input: expected array, received undefined",
    );
    let mut bad_operand = filter.clone();
    bad_operand["settings"]["input"]["stepFilters"][0]["operand"] = json!("EQUALS");
    assert_names(&bad_operand, "stepFilters.0.operand: Invalid input");
    let mut legacy_operand = filter.clone();
    legacy_operand["settings"]["input"]["stepFilters"][0]["operand"] = json!("isNotEmpty");
    assert_accepted(&legacy_operand);
    let mut stray_filter_key = filter.clone();
    stray_filter_key["settings"]["input"]["stepFilters"][0]["extra"] = json!(1);
    assert_accepted(&stray_filter_key);

    let if_else = step(
        "IF_ELSE",
        "If else step",
        json!({
            "stepFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }],
            "stepFilters": [],
            "branches": [{ "id": "branch-true", "nextStepIds": [], "filterGroupId": "group-1" }]
        }),
    );
    assert_accepted(&if_else);
    let missing_branches = without_reference(&if_else, "branches");
    assert_names(
        &missing_branches,
        "settings.input.branches: Invalid input: expected array, received undefined",
    );
    let mut untyped_branch = if_else.clone();
    untyped_branch["settings"]["input"]["branches"][0]["nextStepIds"] = json!("step-1");
    assert_names(
        &untyped_branch,
        "branches.0.nextStepIds: Invalid input: expected array, received string",
    );
}

#[test]
fn iterator_items_are_an_array_or_a_rendered_string() {
    let base = step("ITERATOR", "Iterator step", json!({ "items": [1, 2] }));
    assert_accepted(&base);
    assert_accepted(&reference(&base, "items", json!("{{trigger.rows}}")));
    assert_names(
        &reference(&base, "items", Value::Null),
        "settings.input.items: Invalid input",
    );
    assert_names(
        &reference(&base, "items", json!(4)),
        "settings.input.items: Invalid input",
    );
    let mut flag = base.clone();
    flag["settings"]["input"]["shouldContinueOnIterationFailure"] = json!("yes");
    assert_names(
        &flag,
        "shouldContinueOnIterationFailure: Invalid input: expected boolean, received string",
    );
    let mut step_ids = base.clone();
    step_ids["settings"]["input"]["initialLoopStepIds"] = json!([STEP_ID, 4]);
    assert_names(
        &step_ids,
        "initialLoopStepIds.1: Invalid input: expected string, received number",
    );
}

#[test]
fn an_http_request_checks_method_headers_and_body() {
    let base = step(
        "HTTP_REQUEST",
        "HTTP step",
        json!({ "url": "https://example.com", "method": "GET" }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(&base, "body", json!("raw string payload")));

    let mut bad_method = base.clone();
    bad_method["settings"]["input"]["method"] = json!("TRACE");
    assert_names(
        &bad_method,
        "settings.input.method: Invalid option: expected one of \"GET\"",
    );
    let missing_method = without_reference(&base, "method");
    assert_names(
        &missing_method,
        "settings.input.method: Invalid input: expected string, received undefined",
    );
    let mut nested_body = base.clone();
    nested_body["settings"]["input"]["body"] = json!({ "nested": { "deep": 1 } });
    assert_names(&nested_body, "settings.input.body.nested: Invalid input");
    let mut array_body = base.clone();
    array_body["settings"]["input"]["body"] = json!({ "list": [[1]] });
    assert_names(&array_body, "body.list: Invalid input");
    let mut numeric_header = base.clone();
    numeric_header["settings"]["input"]["headers"] = json!({ "count": 3 });
    assert_names(
        &numeric_header,
        "headers.count: Invalid input: expected string, received number",
    );
    let mut scalar_header = base.clone();
    scalar_header["settings"]["input"]["headers"] = json!("none");
    assert_names(
        &scalar_header,
        "settings.input.headers: Invalid input: expected record, received string",
    );
    let missing_url = without_reference(&base, "url");
    assert_names(
        &missing_url,
        "settings.input.url: Invalid input: expected string, received undefined",
    );
}

#[test]
fn an_agent_step_checks_the_response_format_and_its_keys() {
    let base = step(
        "AI_AGENT",
        "Agent step",
        json!({ "prompt": "Summarise", "responseFormat": { "type": "text" } }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(
        &base,
        "responseFormat",
        json!({
            "type": "json",
            "schema": {
                "type": "object",
                "properties": {
                    "sentiment": { "type": "string", "description": "tone" },
                    "score": { "type": "number" }
                },
                "required": ["sentiment"],
                "additionalProperties": false
            }
        }),
    ));

    let mut bad_key = base.clone();
    bad_key["settings"]["input"]["responseFormat"] = json!({
        "type": "json",
        "schema": { "type": "object", "properties": { "bad key!": { "type": "string" } } }
    });
    assert_names(
        &bad_key,
        "responseFormat.schema.properties: Output field names can only contain letters, numbers, underscores, dots or hyphens (max 64 characters)",
    );
    let mut bad_property_type = base.clone();
    bad_property_type["settings"]["input"]["responseFormat"] = json!({
        "type": "json",
        "schema": { "type": "object", "properties": { "out": { "type": "array" } } }
    });
    assert_names(
        &bad_property_type,
        "responseFormat.schema.out.type: Invalid option: expected one of \"string\"",
    );
    let mut bad_discriminator = base.clone();
    bad_discriminator["settings"]["input"]["responseFormat"] = json!({ "type": "yaml" });
    assert_names(
        &bad_discriminator,
        "responseFormat.type: Invalid discriminator value",
    );
    let missing_schema = json!({ "type": "json", "schema": { "type": "object" } });
    let mut no_schema = base.clone();
    no_schema["settings"]["input"]["responseFormat"] = missing_schema;
    assert_names(
        &no_schema,
        "schema.properties: Invalid input: expected record, received undefined",
    );
    let mut bad_literal = base.clone();
    bad_literal["settings"]["input"]["responseFormat"] = json!({
        "type": "json",
        "schema": {
            "type": "array",
            "properties": {},
            "additionalProperties": true
        }
    });
    assert_names(
        &bad_literal,
        "schema.type: Invalid input: expected 'object'",
    );
    assert_names(
        &bad_literal,
        "schema.additionalProperties: Invalid input: expected 'false'",
    );
    for key in [
        "agentId",
        "instructions",
        "modelId",
        "prompt",
        "workspaceMemberId",
        "humanInputInstructions",
    ] {
        let mut mutated = reference(&base, key, json!(4));
        mutated["settings"]["input"][key] = json!(4);
        assert_names(
            &mutated,
            &format!("settings.input.{key}: Invalid input: expected string, received number"),
        );
    }
}

#[test]
fn an_agent_step_bounds_its_scope_and_native_tools() {
    let base = step("AI_AGENT", "Agent step", json!({ "prompt": "Summarise" }));
    let mut stray_scope_key = base.clone();
    stray_scope_key["settings"]["input"]["scope"] = json!({
        "canReadAllObjectRecords": true,
        "objectPermissions": [{ "objectUniversalIdentifier": "company", "canReadObjectRecords": true, "mystery": 1 }]
    });
    assert_names(
        &stray_scope_key,
        "scope.objectPermissions.0: Unrecognized key: \"mystery\"",
    );
    let mut stray_field_key = base.clone();
    stray_field_key["settings"]["input"]["scope"] = json!({
        "fieldPermissions": [{ "objectUniversalIdentifier": "company", "fieldUniversalIdentifier": "name", "canUpdateFieldValue": true, "extra": 1 }]
    });
    assert_names(
        &stray_field_key,
        "scope.fieldPermissions.0: Unrecognized key: \"extra\"",
    );
    let mut string_flag = base.clone();
    string_flag["settings"]["input"]["scope"] = json!({ "canReadAllObjectRecords": "yes" });
    assert_names(
        &string_flag,
        "scope.canReadAllObjectRecords: Invalid input: expected boolean, received string",
    );
    let mut bad_identifiers = base.clone();
    bad_identifiers["settings"]["input"]["scope"] =
        json!({ "permissionFlagUniversalIdentifiers": [1] });
    assert_names(
        &bad_identifiers,
        "permissionFlagUniversalIdentifiers.0: Invalid input: expected string, received number",
    );
    let mut disabled_tool = base.clone();
    disabled_tool["settings"]["input"]["modelConfiguration"] =
        json!({ "webSearch": { "enabled": "true" } });
    assert_names(
        &disabled_tool,
        "modelConfiguration.webSearch.enabled: Invalid input: expected boolean, received string",
    );
    let mut conversation = base.clone();
    conversation["settings"]["input"]["conversation"] = json!({ "scope": "WORKSPACE" });
    assert_names(
        &conversation,
        "conversation.scope: Invalid option: expected one of \"RUN\"",
    );
}

#[test]
fn a_classify_step_bounds_answer_names_and_question_rows() {
    let base = step(
        "CLASSIFY",
        "Classify step",
        json!({
            "state": "{{trigger.body}}",
            "questions": [{
                "id": STEP_ID,
                "name": "intent",
                "type": "choice",
                "instructions": "Pick the intent",
                "criteria": [{ "id": OTHER_ID, "name": "support" }]
            }]
        }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(
        &base,
        "questions",
        json!([{
            "id": STEP_ID,
            "name": "",
            "type": "boolean",
            "instructions": "Is it urgent",
            "criteria": []
        }]),
    ));

    let mut dotted = base.clone();
    dotted["settings"]["input"]["questions"][0]["name"] = json!("a.b");
    assert_only(
        &dotted,
        "INVALID_STEP_PARAMS",
        "Step \"Classify step\" configuration is invalid - settings.input.questions.0.name: Answer name must be empty or contain 1 to 64 characters using only letters, digits, underscores and dashes",
    );
    let mut spliced = base.clone();
    spliced["settings"]["input"]["questions"][0]["name"] = json!(42);
    assert_names(
        &spliced,
        "questions.0.name: Invalid input: expected string, received number",
    );
    let mut bad_type = base.clone();
    bad_type["settings"]["input"]["questions"][0]["type"] = json!("rank");
    assert_names(
        &bad_type,
        "questions.0.type: Invalid option: expected one of \"choice\"",
    );
    let mut bad_question_id = base.clone();
    bad_question_id["settings"]["input"]["questions"][0]["id"] = json!("question-1");
    assert_names(&bad_question_id, "questions.0.id: Invalid UUID");
    let mut bad_criterion_id = base.clone();
    bad_criterion_id["settings"]["input"]["questions"][0]["criteria"][0]["id"] = json!("c-1");
    assert_names(&bad_criterion_id, "criteria.0.id: Invalid UUID");
    let missing_criteria = json!({
        "state": "{{trigger.body}}",
        "questions": [{
            "id": STEP_ID,
            "name": "intent",
            "type": "choice",
            "instructions": "Pick the intent"
        }]
    });
    assert_names(
        &step("CLASSIFY", "Classify step", missing_criteria),
        "questions.0.criteria: Invalid input: expected array, received undefined",
    );
    let missing_questions = without_reference(&base, "questions");
    assert_names(
        &missing_questions,
        "settings.input.questions: Invalid input: expected array, received undefined",
    );
    let missing_state = without_reference(&base, "state");
    assert_names(
        &missing_state,
        "settings.input.state: Invalid input: expected string, received undefined",
    );
}

#[test]
fn a_chat_message_step_requires_the_member_title_and_text() {
    let base = step(
        "SEND_CHAT_MESSAGE",
        "Chat step",
        json!({ "workspaceMemberId": STEP_ID, "title": "Digest", "text": "Body" }),
    );
    assert_accepted(&base);
    for key in ["workspaceMemberId", "title", "text"] {
        let missing = without_reference(&base, key);
        assert_names(
            &missing,
            &format!("settings.input.{key}: Invalid input: expected string, received undefined"),
        );
    }
    let mut scalar_tool = base.clone();
    scalar_tool["settings"]["input"]["toolCall"] = json!("tool");
    assert_names(
        &scalar_tool,
        "settings.input.toolCall: Invalid input: expected object, received string",
    );
    let mut arguments_missing = base.clone();
    arguments_missing["settings"]["input"]["toolCall"] = json!({ "toolName": "updateRecord" });
    assert_names(
        &arguments_missing,
        "toolCall.arguments: Invalid input: expected record, received undefined",
    );
    let mut arguments_scalar = base.clone();
    arguments_scalar["settings"]["input"]["toolCall"] =
        json!({ "toolName": "updateRecord", "arguments": "name" });
    assert_names(
        &arguments_scalar,
        "toolCall.arguments: Invalid input: expected record, received string",
    );
}

#[test]
fn a_calendar_step_requires_the_three_booleans() {
    let valid = json!({
        "connectedAccountId": "account-1",
        "title": "Kickoff",
        "startsAt": "2026-12-03T09:00:00.000Z",
        "endsAt": "2026-12-03T09:30:00.000Z",
        "isFullDay": false,
        "sendInvitations": true,
        "addConferencing": false,
        "description": "Sync",
        "location": "Room",
        "timeZone": "Asia/Ho_Chi_Minh",
        "attendees": "ada@example.com"
    });
    let base = step("CREATE_CALENDAR_EVENT", "Calendar step", valid.clone());
    assert_accepted(&base);
    for key in ["isFullDay", "sendInvitations", "addConferencing"] {
        let mut mutated = base.clone();
        mutated["settings"]["input"][key] = json!("true");
        assert_names(
            &mutated,
            &format!("settings.input.{key}: Invalid input: expected boolean, received string"),
        );
        let removed = without_reference(&base, key);
        assert_names(
            &removed,
            &format!("settings.input.{key}: Invalid input: expected boolean, received undefined"),
        );
    }
    let mut optional_number = base.clone();
    optional_number["settings"]["input"]["location"] = json!(5);
    assert_names(
        &optional_number,
        "settings.input.location: Invalid input: expected string, received number",
    );
}

#[test]
fn a_delay_step_checks_its_type_and_unit_bounds() {
    let base = step(
        "DELAY",
        "Delay step",
        json!({ "delayType": "DURATION", "duration": { "minutes": 5 } }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(&base, "delayType", json!("SCHEDULED_DATE")));
    let mut negative = base.clone();
    negative["settings"]["input"]["duration"]["minutes"] = json!(-1);
    assert_names(
        &negative,
        "duration.minutes: Too small: number must be >= 0",
    );
    let mut scalar_duration = base.clone();
    scalar_duration["settings"]["input"]["duration"] = json!(5);
    assert_names(
        &scalar_duration,
        "settings.input.duration: Invalid input: expected object, received number",
    );
    let mut bad_unit = base.clone();
    bad_unit["settings"]["input"]["duration"]["weeks"] = json!(1);
    assert_accepted(&bad_unit);
    let mut string_unit = base.clone();
    string_unit["settings"]["input"]["duration"]["hours"] = json!("{{trigger.hours}}");
    assert_accepted(&string_unit);
    let mut object_unit = base.clone();
    object_unit["settings"]["input"]["duration"]["hours"] = json!({ "v": 1 });
    assert_names(&object_unit, "duration.hours: Invalid input");
    let bad_type = reference(&base, "delayType", json!("HOURS"));
    assert_names(
        &bad_type,
        "settings.input.delayType: Invalid option: expected one of \"SCHEDULED_DATE\"",
    );
    let missing_type = without_reference(&base, "delayType");
    assert_names(
        &missing_type,
        "settings.input.delayType: Invalid input: expected string, received undefined",
    );
}

#[test]
fn a_wait_step_requires_an_event_name_and_accepts_nullable_options() {
    let base = step(
        "WAIT_FOR_EVENT",
        "Wait step",
        json!({ "eventName": "task.created", "recordId": "{{trigger.id}}" }),
    );
    assert_accepted(&base);
    assert_accepted(&reference(&base, "recordId", Value::Null));
    let missing_event = without_reference(&base, "eventName");
    assert_names(
        &missing_event,
        "settings.input.eventName: Invalid input: expected string, received undefined",
    );
    let mut scalar_fields = base.clone();
    scalar_fields["settings"]["input"]["updatedFields"] = json!("name");
    assert_names(
        &scalar_fields,
        "settings.input.updatedFields: Invalid input: expected array, received string",
    );
    let mut bad_field_item = base.clone();
    bad_field_item["settings"]["input"]["updatedFields"] = json!(["name", 2]);
    assert_names(
        &bad_field_item,
        "updatedFields.1: Invalid input: expected string, received number",
    );
    let mut negative_timeout = base.clone();
    negative_timeout["settings"]["input"]["timeout"] = json!({ "hours": -2 });
    assert_names(
        &negative_timeout,
        "timeout.hours: Too small: number must be >= 0",
    );
    let mut null_timeout = base.clone();
    null_timeout["settings"]["input"]["timeout"] = Value::Null;
    assert_accepted(&null_timeout);
}

#[test]
fn a_form_step_takes_an_array_of_fields() {
    let mut base = step(
        "FORM",
        "Form step",
        json!([{ "id": "field-1", "name": "reason", "label": "Reason", "type": "TEXT" }]),
    );
    base["settings"]["instructions"] = json!("Fill this in");
    assert_accepted(&base);
    assert_accepted(&without_settings_key(&base, "instructions"));
    assert_accepted(&step("FORM", "Form step", json!([])));

    let object_input = step(
        "FORM",
        "Form step",
        json!({ "0": { "id": "field-1", "name": "reason", "label": "Reason", "type": "TEXT" } }),
    );
    assert_names(
        &object_input,
        "settings.input: Invalid input: expected array, received object",
    );

    let mut scalar_field = base.clone();
    scalar_field["settings"]["input"][0] = json!("field-1");
    assert_names(
        &scalar_field,
        "settings.input.0: Invalid input: expected object, received string",
    );

    let mut bad_type = base.clone();
    bad_type["settings"]["input"][0]["type"] = json!("BOOL");
    assert_names(&bad_type, "settings.input.0.type: Invalid input");
    assert_eq!(issues_of(&bad_type).len(), 1);

    let mut missing_label = base.clone();
    missing_label["settings"]["input"][0]
        .as_object_mut()
        .expect("object")
        .remove("label");
    assert_names(
        &missing_label,
        "input.0.label: Invalid input: expected string, received undefined",
    );

    let mut value_field = base.clone();
    value_field["settings"]["input"][0]["value"] = json!({ "anything": true });
    assert_accepted(&value_field);

    let mut scalar_settings = base.clone();
    scalar_settings["settings"]["input"][0]["settings"] = json!("none");
    assert_names(
        &scalar_settings,
        "input.0.settings: Invalid input: expected record, received string",
    );

    let mut bad_instructions = base.clone();
    bad_instructions["settings"]["instructions"] = json!(4);
    assert_names(
        &bad_instructions,
        "settings.instructions: Invalid input: expected string, received number",
    );
}

#[test]
fn an_empty_step_only_needs_an_input_object() {
    assert_accepted(&step("EMPTY", "Empty step", json!({})));
    assert_names(
        &step("EMPTY", "Empty step", json!("x")),
        "settings.input: Invalid input: expected object, received string",
    );
    assert_names(
        &without_settings_key(&step("EMPTY", "Empty step", json!({})), "input"),
        "settings.input: Invalid input: expected object, received undefined",
    );
    assert_accepted(&step("EMPTY", "Empty step", json!({ "anything": 1 })));
}

#[test]
fn optional_output_schemas_only_apply_to_four_action_types() {
    for kind in ["CODE", "LOGIC_FUNCTION", "MCP_TOOL", "HTTP_REQUEST"] {
        let mut mutated = step(
            kind,
            "Step",
            if kind == "CODE" {
                code_input()
            } else if kind == "LOGIC_FUNCTION" {
                json!({ "logicFunctionId": STEP_ID, "logicFunctionInput": {} })
            } else if kind == "MCP_TOOL" {
                json!({ "mcpServerId": "s", "toolName": "t", "toolInput": {} })
            } else {
                json!({ "url": "https://example.com", "method": "GET" })
            },
        );
        mutated["settings"]["expectedOutputSchema"] = json!({ "type": "object" });
        assert_accepted(&mutated);
        mutated["settings"]["expectedOutputSchema"] = json!("schema");
        assert_names(
            &mutated,
            "settings.expectedOutputSchema: Invalid input: expected object, received string",
        );
    }
    let mut stray = step("CREATE_RECORD", "Record step", record_input());
    stray["settings"]["stray"] = json!(1);
    assert_accepted(&stray);
}

#[test]
fn issues_carry_the_reference_json_shape() {
    let bad = step(
        "CREATE_RECORD",
        "Record step",
        json!({ "objectName": "company" }),
    );
    let issues = issues_of(&bad);
    assert_eq!(issues.len(), 1);
    let json = issues[0].to_json();
    assert_eq!(
        json.as_object()
            .expect("object")
            .keys()
            .cloned()
            .collect::<Vec<String>>(),
        vec!["severity", "code", "message", "stepId"]
    );
    assert_eq!(json["severity"], json!("error"));
    assert_eq!(json["code"], json!("INVALID_STEP_PARAMS"));
    assert_eq!(json["stepId"], json!(STEP_ID));
}

#[test]
fn a_step_without_a_name_is_labelled_by_its_id() {
    let mut unnamed = without_step_key(&step("CODE", "Code step", code_input()), "name");
    unnamed
        .as_object_mut()
        .expect("object")
        .insert("name".to_string(), json!(""));
    let messages = messages_of(&unnamed);
    assert!(
        messages.iter().all(|message| message.contains("Step \"\"")),
        "an empty name is used verbatim: {messages:?}"
    );
    let removed = without_step_key(&step("CODE", "Code step", code_input()), "name");
    assert_names(
        &removed,
        &format!("Step \"{STEP_ID}\" configuration is invalid"),
    );
}

#[test]
fn validation_walks_the_steps_in_order() {
    let good = step("CODE", "Code step", code_input());
    let mut bad = step("CODE", "Bad step", code_input());
    bad.as_object_mut().expect("object")["id"] = json!("nope");
    let issues = validate_steps_params(&json!([good, bad]));
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].step_id.as_deref(), Some("nope"));
    assert_eq!(
        issues[0].message,
        "Step \"Bad step\" configuration is invalid - id: Invalid UUID"
    );
    assert_eq!(
        validate_steps_params(&Value::Null),
        Vec::<StepValidationIssue>::new()
    );
    assert_eq!(
        validate_steps_params(&json!({})),
        Vec::<StepValidationIssue>::new()
    );
    assert_eq!(
        validate_steps_params(&json!([])),
        Vec::<StepValidationIssue>::new()
    );
    let scalar = validate_steps_params(&json!(["step"]));
    assert_eq!(scalar.len(), 1);
    assert_eq!(
        scalar[0].message,
        "Step \"undefined\" configuration is invalid - Invalid input: expected object, received string"
    );
    assert_eq!(scalar[0].step_id, None);
}

#[test]
fn uuid_and_reference_predicates_match_the_reference() {
    assert!(is_valid_uuid(STEP_ID));
    assert!(is_valid_uuid(OTHER_ID));
    assert!(!is_valid_uuid(""));
    assert!(!is_valid_uuid(&"a".repeat(36)));
    assert!(!is_valid_uuid("8d5a0b6c-3f1e-4e4a-9a3b-2f6d1c0e7a1"));
    assert!(is_email_document_json(&body_document(true).to_string()));
    assert!(!is_email_document_json(""));
    assert!(!is_email_document_json("null"));
    assert!(is_canonical_email_document_json(
        &body_document(true).to_string()
    ));
    assert!(!is_canonical_email_document_json(
        &body_document(false).to_string()
    ));
    assert_eq!(parse_json_loose("{\"a\":1}"), Some(json!({ "a": 1 })));
    assert_eq!(parse_json_loose("{"), None);
}

#[test]
fn the_email_document_recogniser_covers_the_reference_block_set() {
    for node in [
        json!({ "type": "paragraph", "content": [{ "type": "text", "text": "Hi" }] }),
        json!({ "type": "heading", "attrs": { "level": 2 } }),
        json!({ "type": "bulletList", "content": [{ "type": "listItem", "content": [
            { "type": "paragraph", "content": [{ "type": "text", "text": "one" }] }
        ] }] }),
        json!({ "type": "orderedList", "content": [{ "type": "listItem", "content": [
            { "type": "paragraph" }
        ] }] }),
        json!({ "type": "blockquote", "content": [{ "type": "paragraph" }] }),
        json!({ "type": "image", "attrs": { "src": "https://example.com/a.png", "fileId": STEP_ID } }),
        json!({ "type": "section", "attrs": { "style": {} }, "content": [{ "type": "paragraph" }] }),
        json!({ "type": "columns", "attrs": { "style": {} }, "content": [
            { "type": "column", "attrs": { "width": 50 }, "content": [{ "type": "paragraph" }] },
            { "type": "column", "attrs": { "width": 50 }, "content": [{ "type": "paragraph" }] }
        ] }),
        json!({ "type": "button", "attrs": { "href": "https://example.com" }, "content": [
            { "type": "text", "text": "Open" }
        ] }),
        json!({ "type": "divider", "attrs": { "style": {} } }),
        json!({ "type": "html", "attrs": { "html": "<p>Hi</p>" } }),
        json!({ "type": "htmlDocument", "attrs": { "html": "<p>Hi</p>" } }),
        json!({ "type": "htmlDocument", "attrs": { "html": "" } }),
    ] {
        let document = json!({ "type": "doc", "content": [node] });
        assert!(
            is_valid_email_document(&document),
            "the reference accepts {document}"
        );
    }
}

#[test]
fn the_email_document_recogniser_rejects_out_of_shape_nodes() {
    for node in [
        json!({ "type": "sparkles" }),
        json!({ "type": "paragraph", "content": [{ "type": "sparkles" }] }),
        json!({ "type": "heading", "attrs": { "level": 7 } }),
        json!({ "type": "heading", "attrs": {} }),
        json!({ "type": "image", "attrs": { "src": "https://a", "fileId": "not-a-uuid" } }),
        json!({ "type": "button", "attrs": {} }),
        json!({ "type": "html", "attrs": {} }),
        json!({ "type": "htmlDocument", "attrs": { "html": 42 } }),
        json!({ "type": "html", "attrs": { "html": "a".repeat(100_001) } }),
        json!({ "type": "bulletList", "content": [] }),
        json!({ "type": "columns", "attrs": { "style": {} }, "content": [
            { "type": "column", "attrs": { "width": 50 }, "content": [{ "type": "paragraph" }] }
        ] }),
        json!({ "type": "section", "attrs": { "style": "inline" } }),
        json!({ "type": "text" }),
    ] {
        let document = json!({ "type": "doc", "content": [node] });
        assert!(
            !is_valid_email_document(&document),
            "the reference rejects {document}"
        );
    }
    assert!(!is_valid_email_document(&json!("<p>Hi</p>")));
    assert!(!is_valid_email_document(&json!({ "type": "page" })));
    assert!(!is_valid_email_document(&json!({
        "type": "doc",
        "attrs": { "schemaVersion": 2 }
    })));
    assert!(!is_valid_email_document(&json!({
        "type": "doc",
        "attrs": { "canvasTheme": { "textAlign": "justify" } }
    })));
    assert!(is_valid_email_document(&json!({
        "type": "doc",
        "attrs": { "canvasTheme": { "textAlign": "center", "background": "#fff" }, "schemaVersion": 1 }
    })));
    assert!(is_valid_email_document(&json!({ "type": "doc" })));
}

#[test]
fn a_canonical_document_carries_the_current_schema_version() {
    let versioned = body_document(true);
    let unversioned = body_document(false);
    assert_eq!(
        email_document_attrs_version_of(&versioned),
        Some(EMAIL_DOCUMENT_SCHEMA_VERSION)
    );
    assert_eq!(email_document_attrs_version_of(&unversioned), None);
    assert!(is_canonical_email_document(&versioned));
    assert!(!is_canonical_email_document(&unversioned));
    assert!(!is_canonical_email_document(&json!({
        "type": "doc",
        "attrs": { "schemaVersion": 0 }
    })));
}

fn email_document_attrs_version_of(value: &Value) -> Option<i64> {
    super::email_document::email_document_attrs_version(value)
}

const WAIT_NOW_MS: i64 = 1_791_108_000_000;

fn trigger_context() -> Value {
    json!({ "trigger": { "object": { "id": "company-id" } } })
}

fn wait_step(input: Value) -> Value {
    step("WAIT_FOR_EVENT", "Wait for event", input)
}

fn pick_step(input: Value) -> Value {
    step("PICK_RECORD", "Pick a record", input)
}

fn wait_error(input: Value, context: &Value) -> super::error::WorkflowStepExecutorError {
    wait_for_event_action_output(&wait_step(input), context, WAIT_NOW_MS)
        .expect_err("the step should refuse")
}

fn wait_output(input: Value, context: &Value) -> Value {
    wait_for_event_action_output(&wait_step(input), context, WAIT_NOW_MS)
        .expect("wait output")
        .wait
        .expect("the step should arm a wait")
}

fn wait_keys(wait: &Value) -> Vec<String> {
    wait.as_object()
        .expect("wait object")
        .keys()
        .cloned()
        .collect()
}

#[test]
fn a_wait_step_arms_the_event_for_the_record_its_variable_resolves_to() {
    let output = wait_for_event_action_output(
        &wait_step(json!({
            "eventName": "company.updated",
            "recordId": "{{trigger.object.id}}",
            "updatedFields": ["stage"]
        })),
        &trigger_context(),
        WAIT_NOW_MS,
    )
    .expect("wait output");

    assert_eq!(
        output.wait,
        Some(json!({
            "type": "EVENT",
            "eventName": "company.updated",
            "recordId": "company-id",
            "updatedFields": ["stage"]
        }))
    );
    assert_eq!(
        output.result, None,
        "arming a wait hands the step no result"
    );
    assert_eq!(output.error, None);
}

#[test]
fn a_wait_step_expires_after_its_timeout() {
    assert_eq!(
        wait_output(
            json!({ "eventName": "task.created", "timeout": { "days": 1, "hours": "2", "minutes": "" } }),
            &trigger_context()
        ),
        json!({
            "type": "EVENT",
            "eventName": "task.created",
            "expiresAt": "2026-10-05T12:00:00.000Z"
        })
    );
}

#[test]
fn a_wait_step_writes_its_wait_keys_in_the_reference_order() {
    let wait = wait_output(
        json!({
            "eventName": "deal.updated",
            "recordId": "{{trigger.object.id}}",
            "updatedFields": ["stage"],
            "timeout": { "minutes": 5 }
        }),
        &trigger_context(),
    );

    assert_eq!(
        wait_keys(&wait),
        vec![
            String::from("type"),
            String::from("eventName"),
            String::from("recordId"),
            String::from("updatedFields"),
            String::from("expiresAt")
        ]
    );
}

#[test]
fn a_wait_step_without_options_arms_only_its_event() {
    let wait = wait_output(json!({ "eventName": "company.created" }), &json!({}));

    assert_eq!(
        wait,
        json!({ "type": "EVENT", "eventName": "company.created" })
    );
    assert_eq!(
        wait_keys(&wait),
        vec![String::from("type"), String::from("eventName")]
    );
}

#[test]
fn a_wait_step_drops_empty_and_null_options() {
    assert_eq!(
        wait_output(
            json!({ "eventName": "person.updated", "updatedFields": [], "timeout": null }),
            &json!({})
        ),
        json!({ "type": "EVENT", "eventName": "person.updated" })
    );
    assert_eq!(
        wait_output(
            json!({ "eventName": "person.updated", "recordId": "", "timeout": { "seconds": 0 } }),
            &json!({})
        ),
        json!({ "type": "EVENT", "eventName": "person.updated" })
    );
}

#[test]
fn a_wait_step_refuses_to_widen_when_its_record_resolves_to_nothing() {
    let error = wait_error(
        json!({ "eventName": "company.updated", "recordId": "{{trigger.missing.id}}" }),
        &trigger_context(),
    );

    assert_eq!(error.message, WAIT_UNRESOLVED_RECORD_MESSAGE);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepInput);
}

#[test]
fn a_wait_step_refuses_a_timeout_it_cannot_read() {
    let error = wait_error(
        json!({ "eventName": "company.updated", "timeout": { "hours": "soon" } }),
        &trigger_context(),
    );

    assert_eq!(error.message, DURATION_NON_NEGATIVE_MESSAGE);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepInput);
}

#[test]
fn a_wait_step_refuses_a_timeout_too_long_to_schedule() {
    let error = wait_error(
        json!({ "eventName": "company.updated", "timeout": { "days": 100000000 } }),
        &trigger_context(),
    );

    assert_eq!(error.message, DURATION_ONE_YEAR_MESSAGE);
}

#[test]
fn a_wait_step_refuses_an_event_it_could_never_match() {
    let object_name = wait_error(json!({ "eventName": "my_object.created" }), &json!({}));
    let no_suffix = wait_error(json!({ "eventName": "company" }), &json!({}));
    let no_name = wait_error(json!({}), &json!({}));

    assert_eq!(
        object_name.message,
        "Invalid event to wait for: \"my_object.created\""
    );
    assert_eq!(no_suffix.message, "Invalid event to wait for: \"company\"");
    assert_eq!(no_name.message, "Invalid event to wait for: \"undefined\"");
}

#[test]
fn a_wait_step_refuses_a_step_of_another_type() {
    let error = wait_for_event_action_output(
        &step("DELAY", "Delay", json!({ "eventName": "company.updated" })),
        &json!({}),
        WAIT_NOW_MS,
    )
    .expect_err("the step is not a wait for event action");

    assert_eq!(error.message, WAIT_NOT_A_WAIT_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);
}

#[test]
fn the_wait_event_name_predicate_matches_the_reference_pattern() {
    for suffix in WAIT_EVENT_SUFFIXES {
        assert!(
            is_wait_event_name(format!("company.{suffix}").as_str()),
            "{suffix} should be a waitable event"
        );
    }

    assert!(is_wait_event_name("task2.deleted"));
    assert!(!is_wait_event_name("Company.created"));
    assert!(!is_wait_event_name("2company.created"));
    assert!(!is_wait_event_name(".created"));
    assert!(!is_wait_event_name("company.created.extra"));
    assert!(!is_wait_event_name("company.created\n"));
    assert!(!is_wait_event_name("company.archived"));
    assert!(!is_wait_event_name("comp-any.created"));
}

#[test]
fn the_duration_helper_adds_the_reference_units() {
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({})).expect("zero"),
        0.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "days": 1, "hours": "2", "minutes": "" }))
            .expect("milliseconds"),
        93_600_000.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "seconds": "30" })).expect("milliseconds"),
        30_000.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "days": true })).expect("milliseconds"),
        86_400_000.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "hours": false, "minutes": null }))
            .expect("milliseconds"),
        0.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "days": "0.5" })).expect("milliseconds"),
        43_200_000.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "minutes": "1e3" })).expect("milliseconds"),
        60_000_000.0
    );
    assert_eq!(
        compute_workflow_duration_in_ms(&json!({ "seconds": 365.0 })).expect("one year"),
        365_000.0
    );
}

#[test]
fn the_duration_helper_refuses_parts_the_reference_refuses() {
    for duration in [
        json!({ "minutes": -1 }),
        json!({ "days": -0.5 }),
        json!({ "hours": "1,5" }),
        json!({ "seconds": "1.2.3" }),
        json!({ "days": [1, 2] }),
        json!({ "days": {} }),
        json!({ "days": 100000000 }),
        json!({ "seconds": 31_536_000_001.0 }),
    ] {
        let error =
            compute_workflow_duration_in_ms(&duration).expect_err("the duration should refuse");

        assert!(
            error.message == DURATION_NON_NEGATIVE_MESSAGE
                || error.message == DURATION_ONE_YEAR_MESSAGE,
            "unexpected refusal for {duration}: {}",
            error.message
        );
    }
}

#[test]
fn the_iso_helper_prints_the_reference_millisecond_utc_form() {
    assert_eq!(iso_from_epoch_ms(WAIT_NOW_MS), "2026-10-04T10:00:00.000Z");
    assert_eq!(
        iso_from_epoch_ms(WAIT_NOW_MS + 1),
        "2026-10-04T10:00:00.001Z"
    );
    assert_eq!(iso_from_epoch_ms(i64::MAX), INVALID_JS_DATE);
}

fn pick_request(input: Value) -> super::exec::PickRecordRequest {
    match pick_record_plan(&pick_step(input), &trigger_context()).expect("pick plan") {
        PickRecordPlan::Request(request) => request,
        PickRecordPlan::StepError(message) => panic!("the step should not refuse: {message}"),
    }
}

fn pick_refusal(input: Value) -> &'static str {
    match pick_record_plan(&pick_step(input), &trigger_context()).expect("pick plan") {
        PickRecordPlan::StepError(message) => message,
        PickRecordPlan::Request(request) => panic!("the step should refuse: {request:?}"),
    }
}

#[test]
fn a_pick_step_reads_its_object_strategy_and_candidates() {
    let request = pick_request(json!({
        "objectName": "person",
        "strategy": "ROUND_ROBIN",
        "recordIds": ["b-id", "a-id"],
        "loadBalance": { "objectNameSingular": "company", "fieldName": "people" }
    }));

    assert_eq!(request.object_name, "person");
    assert_eq!(request.strategy.as_deref(), Some(ROUND_ROBIN_STRATEGY));
    assert_eq!(request.record_ids, vec![json!("b-id"), json!("a-id")]);
    assert_eq!(
        request.load_balance,
        Some(super::exec::PickRecordLoadBalance {
            object_name_singular: Some(String::from("company")),
            field_name: Some(String::from("people")),
        })
    );
}

#[test]
fn a_pick_step_resolves_its_candidates_from_a_variable() {
    let request = pick_record_plan(
        &pick_step(json!({
            "objectName": "{{trigger.objectName}}",
            "strategy": "{{trigger.strategy}}",
            "recordIds": "{{trigger.recordIds}}"
        })),
        &json!({
            "trigger": {
                "objectName": "company",
                "strategy": "LOAD_BALANCED",
                "recordIds": ["c-1", "c-2"]
            }
        }),
    )
    .expect("pick plan");
    let PickRecordPlan::Request(request) = request else {
        panic!("the step should build a request");
    };

    assert_eq!(request.object_name, "company");
    assert_eq!(request.strategy.as_deref(), Some(LOAD_BALANCED_STRATEGY));
    assert_eq!(request.record_ids, vec![json!("c-1"), json!("c-2")]);
    assert_eq!(request.load_balance, None);
}

#[test]
fn a_pick_step_refuses_input_it_cannot_run() {
    assert_eq!(
        pick_refusal(json!({ "recordIds": ["a"] })),
        PICK_INVALID_INPUT_MESSAGE
    );
    assert_eq!(
        pick_refusal(json!({ "objectName": "", "recordIds": ["a"] })),
        PICK_INVALID_INPUT_MESSAGE
    );
    assert_eq!(
        pick_refusal(json!({ "objectName": "person", "recordIds": "{{trigger.object}" })),
        PICK_INVALID_INPUT_MESSAGE
    );
    assert_eq!(
        pick_refusal(json!({ "objectName": "person" })),
        PICK_INVALID_INPUT_MESSAGE
    );
    assert_eq!(
        pick_refusal(json!({ "objectName": "person", "recordIds": [] })),
        PICK_NO_CANDIDATES_MESSAGE
    );
    assert_eq!(
        pick_refusal(json!({ "recordIds": [] })),
        PICK_INVALID_INPUT_MESSAGE,
        "the object name is checked before the candidate list"
    );
}

#[test]
fn a_pick_step_refuses_a_step_of_another_type() {
    let error = pick_record_plan(
        &step("FIND_RECORDS", "Find", json!({ "recordIds": ["a"] })),
        &json!({}),
    )
    .expect_err("the step is not a pick record action");

    assert_eq!(error.message, PICK_NOT_A_PICK_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);
}

#[test]
fn a_pick_step_orders_candidates_by_record_id() {
    let ordered = order_records_by_id(vec![
        json!({ "id": "f0000000-0000-4000-8000-000000000000" }),
        json!({ "id": "0b8d3f1e-1a2b-4c3d-9e8f-000000000001" }),
        json!({ "id": "11111111-1111-4111-8111-111111111111" }),
    ]);
    let ids = ordered.iter().map(record_id_text).collect::<Vec<String>>();

    assert_eq!(
        ids,
        vec![
            String::from("0b8d3f1e-1a2b-4c3d-9e8f-000000000001"),
            String::from("11111111-1111-4111-8111-111111111111"),
            String::from("f0000000-0000-4000-8000-000000000000"),
        ]
    );
    assert_eq!(record_id_text(&json!({ "name": "no id" })), "undefined");
}

#[test]
fn the_least_loaded_candidate_wins_only_on_a_strict_smaller_count() {
    let counts = [
        (String::from("a"), 3.0),
        (String::from("b"), 1.0),
        (String::from("c"), 1.0),
    ]
    .into_iter()
    .collect::<HashMap<String, f64>>();

    assert_eq!(
        least_loaded_index(&["a".into(), "b".into(), "c".into()], &counts),
        1
    );
    assert_eq!(least_loaded_index(&[], &counts), 0);
    assert_eq!(
        least_loaded_index(&["a".into(), "unrelated".into()], &counts),
        1,
        "a candidate with no group counts as zero related records"
    );
    assert_eq!(least_loaded_index(&["a".into(), "b".into()], &counts), 1);
    assert_eq!(
        least_loaded_index(
            &["b".into(), "c".into()],
            &[(String::from("b"), 1.0), (String::from("c"), 1.0)]
                .into_iter()
                .collect::<HashMap<String, f64>>()
        ),
        0,
        "a tie keeps the first ordered candidate"
    );
}

#[test]
fn the_round_robin_cursor_wraps_the_candidate_count() {
    assert_eq!(round_robin_index(1, 3), 0);
    assert_eq!(round_robin_index(2, 3), 1);
    assert_eq!(round_robin_index(3, 3), 2);
    assert_eq!(round_robin_index(4, 3), 0);
    assert_eq!(round_robin_index(7, 1), 0);
}

const CHAT_STEP_ID: &str = "chat-1";
const CHAT_RECIPIENT: &str = "05555555-5555-4555-8555-555555555555";
const CHAT_RUN_ID: &str = "06666666-6666-4666-8666-666666666666";

fn chat_step(input: Value) -> Value {
    json!({
        "id": CHAT_STEP_ID,
        "name": "Send a chat message",
        "type": "SEND_CHAT_MESSAGE",
        "valid": true,
        "settings": { "input": input }
    })
}

fn chat_request(input: Value) -> super::exec::SendChatMessageRequest {
    send_chat_message_plan(
        &chat_step(input),
        &trigger_context(),
        &[chat_step(json!({}))],
        CHAT_RUN_ID,
    )
    .expect("the step should be runnable")
}

fn chat_refusal(input: Value) -> String {
    send_chat_message_plan(
        &chat_step(input),
        &trigger_context(),
        &[chat_step(json!({}))],
        CHAT_RUN_ID,
    )
    .expect_err("the step should refuse")
    .message
}

#[test]
fn a_send_chat_step_reads_recipient_title_and_text() {
    let request = chat_request(json!({
        "workspaceMemberId": CHAT_RECIPIENT,
        "title": "A run needs you",
        "text": "  Person 42 is hot again.  "
    }));

    assert_eq!(request.recipient_id, CHAT_RECIPIENT);
    assert_eq!(request.title, "A run needs you");
    assert_eq!(request.text, "  Person 42 is hot again.  ");
    assert_eq!(request.step_id, CHAT_STEP_ID);
    assert_eq!(request.run_id, CHAT_RUN_ID);
    assert_eq!(request.tool_call, None);
    assert_eq!(
        request.thread_key, CHAT_RUN_ID,
        "the default conversation scope is the run"
    );
    assert_eq!(request.idempotency_key, CHAT_STEP_ID);
    assert_eq!(
        request.fallback_thread_key,
        format!("{CHAT_RUN_ID}:{CHAT_RUN_ID}:{CHAT_STEP_ID}")
    );
}

#[test]
fn a_send_chat_step_falls_back_to_the_step_name_for_the_title() {
    let request = chat_request(json!({
        "workspaceMemberId": CHAT_RECIPIENT,
        "title": "",
        "text": "hello"
    }));

    assert_eq!(
        request.title, "Send a chat message",
        "an empty title is answered by the step name"
    );
}

#[test]
fn a_send_chat_step_refuses_input_it_cannot_run() {
    assert_eq!(
        chat_refusal(json!({ "workspaceMemberId": "member-1", "text": "hello" })),
        CHAT_RECIPIENT_NOT_MEMBER_MESSAGE,
        "a recipient that is not a uuid is not a workspace member"
    );
    assert_eq!(
        chat_refusal(json!({ "workspaceMemberId": CHAT_RECIPIENT })),
        CHAT_TEXT_REQUIRED_MESSAGE,
        "a missing text is refused"
    );
    assert_eq!(
        chat_refusal(json!({ "workspaceMemberId": CHAT_RECIPIENT, "text": "" })),
        CHAT_TEXT_REQUIRED_MESSAGE,
        "an empty text is refused"
    );
    assert_eq!(
        chat_refusal(json!({ "workspaceMemberId": CHAT_RECIPIENT, "text": 12 })),
        CHAT_TEXT_REQUIRED_MESSAGE,
        "a text that is not a string is refused"
    );
}

#[test]
fn a_send_chat_step_refuses_a_step_of_another_type() {
    let error = send_chat_message_plan(
        &pick_step(json!({ "objectName": "person" })),
        &trigger_context(),
        &[],
        CHAT_RUN_ID,
    )
    .expect_err("a pick-record step is not a chat step");

    assert_eq!(error.message, CHAT_NOT_A_CHAT_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);
}

#[test]
fn the_conversation_scope_picks_the_thread_key() {
    let keyed = json!({ "scope": "KEY", "key": "  deal-room  " });
    let request = chat_request(json!({
        "workspaceMemberId": CHAT_RECIPIENT,
        "text": "hello",
        "conversation": keyed
    }));

    assert_eq!(request.thread_key, "key:deal-room");
    assert_eq!(
        request.idempotency_key,
        format!("{CHAT_RUN_ID}:{CHAT_STEP_ID}"),
        "a shared conversation keys every message per run"
    );

    let stepped = chat_request(json!({
        "workspaceMemberId": CHAT_RECIPIENT,
        "text": "hello",
        "conversation": { "scope": "STEP" }
    }));

    assert_eq!(stepped.thread_key, format!("{CHAT_RUN_ID}:{CHAT_STEP_ID}"));
    assert_eq!(
        stepped.idempotency_key, CHAT_STEP_ID,
        "a step-scoped conversation is not run-keyed"
    );

    assert_eq!(
        resolve_conversation_thread_key(
            Some(&json!({ "scope": "KEY" })),
            CONVERSATION_SCOPE_RUN,
            CHAT_RUN_ID,
            CHAT_STEP_ID
        )
        .expect_err("a key scope needs a key")
        .message,
        CHAT_CONVERSATION_KEY_REQUIRED_MESSAGE
    );
    assert_eq!(
        resolve_conversation_thread_key(
            Some(&json!({ "scope": "KEY", "key": "   " })),
            CONVERSATION_SCOPE_RUN,
            CHAT_RUN_ID,
            CHAT_STEP_ID
        )
        .expect_err("a blank key is no key")
        .message,
        CHAT_CONVERSATION_KEY_REQUIRED_MESSAGE
    );
    assert_eq!(
        resolve_conversation_thread_key(None, CONVERSATION_SCOPE_RUN, CHAT_RUN_ID, CHAT_STEP_ID)
            .expect("a scopeless conversation defaults to the run"),
        CHAT_RUN_ID
    );
}

#[test]
fn the_step_execution_key_follows_the_enclosing_iterator() {
    let chat = chat_step(json!({}));
    let iterator = json!({
        "id": "loop-1",
        "type": "ITERATOR",
        "settings": { "input": { "initialLoopStepIds": [CHAT_STEP_ID] } }
    });
    let looped = [iterator.clone(), chat.clone()];

    assert_eq!(
        build_step_execution_key(&looped, CHAT_STEP_ID, &json!({})),
        format!("{CHAT_STEP_ID}:loop-1=0"),
        "an unstarted iterator still numbers the execution"
    );
    assert_eq!(
        build_step_execution_key(
            &looped,
            CHAT_STEP_ID,
            &json!({ "loop-1": { "currentItemIndex": 3 } })
        ),
        format!("{CHAT_STEP_ID}:loop-1=3"),
        "each iteration gets its own execution key"
    );
    assert_eq!(
        build_step_execution_key(
            &[
                json!({ "id": "loop-1", "type": "ITERATOR", "settings": { "input": { "initialLoopStepIds": [] } } }),
                chat.clone()
            ],
            CHAT_STEP_ID,
            &json!({})
        ),
        CHAT_STEP_ID,
        "an empty loop holds no step"
    );
    assert_eq!(
        build_step_execution_key(
            &[iterator, chat],
            "other-1",
            &json!({ "loop-1": { "currentItemIndex": 2 } })
        ),
        "other-1",
        "a step outside the loop is not numbered by it"
    );
}

#[test]
fn the_chat_ids_are_stable_per_thread_key() {
    let thread_id = chat_thread_id(CHAT_RUN_ID);

    assert_eq!(thread_id, chat_thread_id(CHAT_RUN_ID));
    assert_ne!(thread_id, chat_thread_id("key:deal-room"));
    assert_eq!(
        chat_message_id(thread_id, CHAT_STEP_ID),
        chat_message_id(thread_id, CHAT_STEP_ID),
        "a retry re-uses the message id of the first attempt"
    );
    assert_ne!(
        chat_message_id(thread_id, CHAT_STEP_ID),
        chat_message_id(thread_id, "chat-2")
    );

    let (thread, message) = chat_message_records(
        &send_chat_message_plan(
            &chat_step(json!({
                "workspaceMemberId": CHAT_RECIPIENT,
                "title": "Ping",
                "text": "hello"
            })),
            &trigger_context(),
            &[],
            CHAT_RUN_ID,
        )
        .expect("a runnable step"),
    );

    assert_eq!(
        thread.keys().cloned().collect::<Vec<String>>(),
        vec![String::from("id"), String::from("subject")]
    );
    assert_eq!(
        message.keys().cloned().collect::<Vec<String>>(),
        vec![
            String::from("id"),
            String::from("subject"),
            String::from("text"),
            String::from("messageThreadId")
        ]
    );
    assert_eq!(
        message["id"],
        json!(chat_message_id(thread_id, CHAT_STEP_ID).to_string())
    );
    assert_eq!(thread["id"], json!(thread_id.to_string()));
}

#[test]
fn the_send_chat_success_body_carries_only_the_thread_id() {
    let output = chat_message_output(chat_thread_id(CHAT_RUN_ID));

    assert_eq!(output.error, None);
    assert!(!output.is_user_error);
    assert!(output.wait.is_none());
    assert_eq!(
        output.result,
        Some(json!({ "threadId": chat_thread_id(CHAT_RUN_ID).hyphenated().to_string() }))
    );
    assert_eq!(
        output
            .result
            .as_ref()
            .and_then(Value::as_object)
            .expect("the success body is an object")
            .keys()
            .cloned()
            .collect::<Vec<String>>(),
        vec![String::from("threadId")],
        "the delivered body holds nothing but the thread id"
    );
}

#[test]
fn an_awaited_tool_call_is_not_delivered_as_a_plain_message() {
    let request = chat_request(json!({
        "workspaceMemberId": CHAT_RECIPIENT,
        "text": "approve this",
        "toolCall": { "toolName": "approve", "arguments": { "recordId": "r-1" } }
    }));

    assert_eq!(
        request.tool_call,
        Some(json!({ "toolName": "approve", "arguments": { "recordId": "r-1" } }))
    );
}

const CAL_ACCOUNT: &str = "07777777-7777-4777-8777-777777777777";
const CAL_TIMED_START: &str = "2026-07-01T09:00:00Z";
const CAL_TIMED_END: &str = "2026-07-01T10:00:00Z";

fn calendar_step(input: Value) -> Value {
    json!({
        "id": "calendar-1",
        "name": "Create a calendar event",
        "type": "CREATE_CALENDAR_EVENT",
        "valid": true,
        "settings": { "input": input }
    })
}

fn calendar_input_of(input: Value) -> super::exec::CalendarEventInput {
    calendar_event_input(&calendar_step(input), &trigger_context()).expect("the step is runnable")
}

fn calendar_refusal(input: Value) -> String {
    match calendar_event_plan(&calendar_input_of(input)) {
        CalendarEventPlan::Refused(message) => message,
        CalendarEventPlan::Ready(request) => panic!("the composer accepted {request:?}"),
    }
}

fn calendar_request(input: Value) -> super::exec::CalendarEventRequest {
    match calendar_event_plan(&calendar_input_of(input)) {
        CalendarEventPlan::Ready(request) => request,
        CalendarEventPlan::Refused(message) => panic!("the composer refused with {message}"),
    }
}

fn calendar_base() -> Value {
    json!({
        "connectedAccountId": "",
        "title": "Deal kick-off",
        "startsAt": CAL_TIMED_START,
        "endsAt": CAL_TIMED_END,
        "isFullDay": false,
        "sendInvitations": false,
        "addConferencing": false
    })
}

fn calendar_log(input: Value, output: CalendarToolOutput) -> Value {
    build_create_calendar_event_step_log(&calendar_input_of(input), &output, 12)
}

#[test]
fn a_calendar_step_reads_the_event_the_composer_is_asked_to_build() {
    let mut input = calendar_base();
    input["connectedAccountId"] = json!(CAL_ACCOUNT);
    input["title"] = json!("  Deal kick-off  ");
    input["description"] = json!("Agenda for the deal");
    input["location"] = json!("Room 1");
    input["timeZone"] = json!("Asia/Ho_Chi_Minh");
    input["attendees"] = json!("lead@nudge.test, coach@nudge.test");
    input["sendInvitations"] = json!(true);
    input["addConferencing"] = json!(true);
    let request = calendar_request(input);

    assert_eq!(
        request.title, "Deal kick-off",
        "the composer trims the title before it reaches the provider"
    );
    assert_eq!(request.connected_account_id.as_deref(), Some(CAL_ACCOUNT));
    assert_eq!(request.description.as_deref(), Some("Agenda for the deal"));
    assert_eq!(request.location.as_deref(), Some("Room 1"));
    assert_eq!(request.starts_at, CAL_TIMED_START);
    assert_eq!(request.ends_at, CAL_TIMED_END);
    assert_eq!(request.time_zone, "Asia/Ho_Chi_Minh");
    assert_eq!(
        request.attendees,
        vec![
            String::from("lead@nudge.test"),
            String::from("coach@nudge.test")
        ]
    );
    assert!(request.send_invitations);
    assert!(request.add_conferencing);
    assert!(
        !request.is_full_day,
        "the reference default for isFullDay is false"
    );
}

#[test]
fn a_calendar_step_refuses_a_title_the_composer_could_not_use() {
    let mut without_title = calendar_base();
    without_title["title"] = json!(null);

    assert_eq!(
        calendar_refusal(without_title.clone()),
        CALENDAR_TITLE_REQUIRED_MESSAGE,
        "a missing title is refused before any account is looked up"
    );

    without_title["title"] = json!("   ");

    assert_eq!(
        calendar_refusal(without_title),
        CALENDAR_TITLE_REQUIRED_MESSAGE,
        "a blank title is not a title"
    );
}

#[test]
fn a_calendar_step_refuses_timed_boundaries_without_an_offset() {
    let mut no_offset = calendar_base();
    no_offset["startsAt"] = json!("2026-07-01T09:00:00");

    assert_eq!(
        calendar_refusal(no_offset),
        CALENDAR_DATE_TIME_SHAPE_MESSAGE,
        "a timed event needs the offset so the provider cannot guess the instant"
    );

    let mut date_only = calendar_base();
    date_only["startsAt"] = json!("2026-07-01");

    assert_eq!(
        calendar_refusal(date_only),
        CALENDAR_DATE_TIME_SHAPE_MESSAGE,
        "a bare date is not a timed boundary"
    );

    let mut backwards = calendar_base();
    backwards["endsAt"] = json!("2026-07-01T09:00:00Z");

    assert_eq!(
        calendar_refusal(backwards),
        CALENDAR_DATE_TIME_ORDER_MESSAGE,
        "an endsAt equal to startsAt does not advance the event"
    );

    let mut earlier = calendar_base();
    earlier["endsAt"] = json!("2026-07-01T08:00:00Z");

    assert_eq!(
        calendar_refusal(earlier),
        CALENDAR_DATE_TIME_ORDER_MESSAGE,
        "an endsAt before startsAt does not advance the event"
    );

    let mut across_offsets = calendar_base();
    across_offsets["startsAt"] = json!("2026-07-01T16:00:00+08:00");
    across_offsets["endsAt"] = json!("2026-07-01T09:30:00Z");

    assert_eq!(
        calendar_request(across_offsets).starts_at,
        "2026-07-01T16:00:00+08:00",
        "the order is measured on the instants, not on the text"
    );
}

#[test]
fn a_calendar_step_refuses_all_day_boundaries_that_do_not_advance_a_day() {
    let mut same_day = calendar_base();
    same_day["isFullDay"] = json!(true);
    same_day["startsAt"] = json!("2026-07-01");
    same_day["endsAt"] = json!("2026-07-01");

    assert_eq!(
        calendar_refusal(same_day),
        CALENDAR_ALL_DAY_DATE_ORDER_MESSAGE,
        "the exclusive end must fall on a later day"
    );

    let mut impossible = calendar_base();
    impossible["isFullDay"] = json!(true);
    impossible["startsAt"] = json!("2026-02-30");
    impossible["endsAt"] = json!("2026-03-02");

    assert_eq!(
        calendar_refusal(impossible),
        CALENDAR_ALL_DAY_DATE_SHAPE_MESSAGE,
        "a day the calendar does not have is not a date"
    );

    let mut text_date = calendar_base();
    text_date["isFullDay"] = json!(true);
    text_date["startsAt"] = json!("1 July 2026");
    text_date["endsAt"] = json!("2026-07-02");

    assert_eq!(
        calendar_refusal(text_date),
        CALENDAR_ALL_DAY_DATE_SHAPE_MESSAGE,
        "an all-day boundary is a date, not free text"
    );

    let mut timed_text = calendar_base();
    timed_text["isFullDay"] = json!(true);
    timed_text["startsAt"] = json!("2026-07-01T09:00:00Z");
    timed_text["endsAt"] = json!("2026-07-02T09:00:00Z");

    let request = calendar_request(timed_text);

    assert!(request.is_full_day);
    assert_eq!(
        request.starts_at, "2026-07-01T09:00:00Z",
        "the composer keeps the raw boundary and only validates the day it collapses to"
    );
}

#[test]
fn a_calendar_step_answers_utc_when_no_time_zone_is_picked() {
    let request = calendar_request(calendar_base());

    assert_eq!(
        request.time_zone, CALENDAR_DEFAULT_TIME_ZONE,
        "an empty zone means the event is scheduled in UTC"
    );

    let mut empty = calendar_base();
    empty["timeZone"] = json!("");

    assert_eq!(
        calendar_request(empty).time_zone,
        CALENDAR_DEFAULT_TIME_ZONE
    );

    let mut bogus = calendar_base();
    bogus["timeZone"] = json!("Mars/Olympus_Mons");

    assert_eq!(
        calendar_refusal(bogus),
        calendar_time_zone_message("Mars/Olympus_Mons"),
        "a zone the platform does not know is named back in the refusal"
    );
    assert!(is_valid_calendar_time_zone("Asia/Ho_Chi_Minh"));
    assert!(!is_valid_calendar_time_zone("Ho_Chi_Minh"));
}

#[test]
fn a_calendar_step_only_turns_attendees_into_invitations_when_asked() {
    let mut untouched = calendar_base();
    untouched["attendees"] = json!("not-an-email, also-not-an-email");

    assert!(
        calendar_request(untouched).attendees.is_empty(),
        "sendInvitations false never reads the attendee list"
    );

    let mut too_many = calendar_base();
    too_many["sendInvitations"] = json!(true);
    too_many["attendees"] = json!((0..101)
        .map(|index| format!("person{index}@nudge.test"))
        .collect::<Vec<String>>()
        .join(","));

    assert_eq!(
        calendar_refusal(too_many),
        "Too many attendees: 101. Maximum allowed is 100.",
        "the cap is counted before any address is validated"
    );

    let mut invalid = calendar_base();
    invalid["sendInvitations"] = json!(true);
    invalid["attendees"] = json!("lead@nudge.test,  broken , coach@nudge.test");

    assert_eq!(
        calendar_refusal(invalid),
        calendar_invalid_attendees_message(&[String::from("broken")]),
        "the refusal lists only the addresses the reference rejects"
    );
}

#[test]
fn a_calendar_step_refuses_a_connected_account_that_is_not_a_uuid() {
    let mut not_uuid = calendar_base();
    not_uuid["connectedAccountId"] = json!("work-calendar");

    assert_eq!(
        calendar_refusal(not_uuid),
        CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE,
        "a name is not an account id"
    );

    let blank = calendar_request(calendar_base());

    assert_eq!(
        blank.connected_account_id, None,
        "the blank node default asks for the workspace default account instead"
    );
}

#[test]
fn a_calendar_step_refuses_a_step_of_another_type() {
    let error = calendar_event_input(
        &pick_step(json!({ "objectName": "person" })),
        &trigger_context(),
    )
    .expect_err("a pick-record step is not a calendar step");

    assert_eq!(error.message, CALENDAR_NOT_A_CALENDAR_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);
}

#[test]
fn the_calendar_date_helpers_match_the_reference_formats() {
    assert!(is_iso_calendar_date("2026-07-01"));
    assert!(is_iso_calendar_date("0001-01-01"));
    assert!(!is_iso_calendar_date("2026-7-1"));
    assert!(!is_iso_calendar_date("26-07-01"));
    assert!(!is_iso_calendar_date("2026-07-01T00:00:00Z"));
    assert!(!is_iso_calendar_date("2026-00-10"));
    assert!(!is_iso_calendar_date("2026-07-32"));

    assert!(is_iso_offset_date_time("2026-07-01T09:00:00Z"));
    assert!(is_iso_offset_date_time("2026-07-01T09:00:00.500+07:00"));
    assert!(is_iso_offset_date_time("2026-07-01T09:00:00-05:30"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:00:00"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:00:00+0700"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:00:00+07:00:00"));
    assert!(!is_iso_offset_date_time("2026-07-01T24:00:00Z"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:61:00Z"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:00Z"));
    assert!(!is_iso_offset_date_time("2026-07-01T09:00:00.Z"));
}

#[test]
fn the_calendar_scope_helper_matches_the_reference_providers() {
    assert_eq!(
        missing_create_event_scopes("google", &[]),
        vec![GOOGLE_CALENDAR_EVENTS_SCOPE]
    );
    assert_eq!(
        missing_create_event_scopes(
            "google",
            &[
                String::from(GOOGLE_CALENDAR_EVENTS_SCOPE),
                String::from("email")
            ]
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        missing_create_event_scopes("microsoft", &[]),
        vec![MICROSOFT_CALENDARS_READ_WRITE_SCOPE]
    );
    assert_eq!(
        missing_create_event_scopes("imap_smtp_caldav", &[]),
        Vec::<&str>::new(),
        "a non-oauth provider does not gate on scopes"
    );
    assert_eq!(
        calendar_missing_scopes_message("google", &[GOOGLE_CALENDAR_EVENTS_SCOPE]),
        "The connected google account is missing calendar permissions (https://www.googleapis.com/auth/calendar.events). Please reconnect the account to grant calendar access."
    );
}

fn calendar_account(provider: &str, scopes: &[&str], archived: bool) -> CalendarChannelAccount {
    CalendarChannelAccount {
        connected_account_id: String::from(CAL_ACCOUNT),
        provider: String::from(provider),
        scopes: scopes.iter().map(|scope| String::from(*scope)).collect(),
        archived,
    }
}

#[test]
fn the_default_calendar_account_skips_archived_and_unsupported_providers() {
    let rows = vec![
        calendar_account("app", &[], false),
        calendar_account("google", &[GOOGLE_CALENDAR_EVENTS_SCOPE], true),
        calendar_account("microsoft", &[], false),
    ];
    let picked =
        pick_default_calendar_account(&rows).expect("one channel carries a usable account");

    assert_eq!(
        picked.provider, "microsoft",
        "the oldest eligible channel wins, so an archived or unsupported account is passed over"
    );
    assert_eq!(
        pick_default_calendar_account(&rows[..2]),
        None,
        "a workspace whose only accounts are archived or unsupported has no default"
    );
    assert_eq!(
        calendar_scopes_error(&rows[2]),
        Some(calendar_missing_scopes_message(
            "microsoft",
            &[MICROSOFT_CALENDARS_READ_WRITE_SCOPE]
        )),
        "a chosen account without the write scope is refused before the provider is called"
    );
    assert_eq!(
        calendar_scopes_error(&calendar_account("imap_smtp_caldav", &[], false)),
        None
    );
}

#[test]
fn a_calendar_step_log_reports_the_refusal_without_a_provider_write() {
    let output = CalendarToolOutput {
        success: false,
        result: None,
        error: Some(String::from(CALENDAR_TITLE_REQUIRED_MESSAGE)),
    };
    let log = calendar_log(json!({ "startsAt": CAL_TIMED_START }), output);
    let details = log["details"].as_object().expect("the log carries details");

    assert_eq!(details["type"], json!("CREATE_CALENDAR_EVENT"));
    assert_eq!(details["status"], json!("ERROR"));
    assert_eq!(
        details.keys().cloned().collect::<Vec<String>>(),
        vec![
            String::from("type"),
            String::from("status"),
            String::from("startsAt"),
            String::from("error"),
            String::from("durationMs")
        ],
        "only the keys the reference can fill are present, in the order it writes them"
    );
    assert_eq!(details["startsAt"], json!(CAL_TIMED_START));
    assert_eq!(details["error"], json!(CALENDAR_TITLE_REQUIRED_MESSAGE));
    assert_eq!(details["durationMs"], json!(12));
    assert_eq!(log["entries"], json!([]));
    assert_eq!(log["sizeBytes"], json!(0));
}

#[test]
fn a_calendar_step_log_prefers_the_values_the_provider_returned() {
    let output = CalendarToolOutput {
        success: true,
        result: Some(json!({
            "iCalUid": "abc123@nudge",
            "title": "Deal kick-off",
            "startsAt": "2026-07-01T09:00:00.000Z",
            "endsAt": "2026-07-01T10:00:00.000Z",
            "conferenceLink": "https://meet.google.com/x",
            "attendeeCount": 2,
            "connectedAccountId": CAL_ACCOUNT,
        })),
        error: None,
    };
    let log = calendar_log(calendar_base(), output);
    let details = log["details"].as_object().expect("the log carries details");

    assert_eq!(details["status"], json!("SUCCESS"));
    assert_eq!(details["startsAt"], json!("2026-07-01T09:00:00.000Z"));
    assert_eq!(details["iCalUid"], json!("abc123@nudge"));
    assert_eq!(details["attendeeCount"], json!(2));
    assert_eq!(
        details["conferenceLink"],
        json!("https://meet.google.com/x")
    );
    assert_eq!(details["connectedAccountId"], json!(CAL_ACCOUNT));
    assert!(
        !details.contains_key("error"),
        "a delivered event has no error key in the log"
    );
}

fn classify_step(input: Value) -> Value {
    json!({
        "id": "classify-1",
        "name": "Classify a message",
        "type": "CLASSIFY",
        "valid": true,
        "settings": { "input": input }
    })
}

fn classify_question_of(name: Value, kind: Value, instructions: Value, criteria: Value) -> Value {
    json!({
        "id": "0f0f0f0f-0f0f-4f0f-8f0f-0f0f0f0f0f0f",
        "name": name,
        "type": kind,
        "instructions": instructions,
        "criteria": criteria
    })
}

fn classify_input_of(input: Value) -> super::exec::ClassifyInput {
    classify_input(&classify_step(input), &trigger_context()).expect("the step is a classify step")
}

fn classify_refusal(input: Value) -> String {
    match classify_plan(&classify_input_of(input)) {
        ClassifyPlan::Refused(message) => message,
        ClassifyPlan::Ready { questions, .. } => panic!("the composer accepted {questions:?}"),
    }
}

fn classify_ready(input: Value) -> (Option<String>, Vec<(String, ClassifyEvaluationQuestion)>) {
    match classify_plan(&classify_input_of(input)) {
        ClassifyPlan::Ready { state, questions } => (state, questions),
        ClassifyPlan::Refused(message) => panic!("the composer refused with {message}"),
    }
}

fn classify_state_and_rows(rows: Vec<Value>) -> Value {
    json!({ "state": "An inbound support email.", "questions": rows })
}

fn option(name: &str, description: Option<&str>) -> Value {
    match description {
        Some(text) => {
            json!({ "id": "11111111-1111-4111-8111-111111111111", "name": name, "description": text })
        }
        None => json!({ "id": "11111111-1111-4111-8111-111111111111", "name": name }),
    }
}

#[test]
fn a_classify_step_reads_the_questions_the_composer_is_asked_to_build() {
    let (state, questions) = classify_ready(classify_state_and_rows(vec![
        classify_question_of(
            json!("tone"),
            json!("choice"),
            json!("How was it?"),
            json!([option("polite", Some("Courteous")), option("blunt", None)]),
        ),
        classify_question_of(
            json!("quality"),
            json!("score"),
            json!("Score the thread"),
            json!([option("", Some("Needs work")), option("good", Some(""))]),
        ),
        classify_question_of(
            json!("angry"),
            json!("boolean"),
            json!("Is it angry?"),
            json!([]),
        ),
    ]));

    assert_eq!(state.as_deref(), Some("An inbound support email."));
    assert_eq!(
        questions
            .iter()
            .map(|(key, _)| key.clone())
            .collect::<Vec<String>>(),
        vec![
            String::from("tone"),
            String::from("quality"),
            String::from("angry")
        ],
        "the answer keys are the question names in editor order"
    );

    let ClassifyEvaluationQuestion::Choice {
        instructions,
        criteria,
    } = &questions[0].1
    else {
        panic!("the first question is a choice question")
    };

    assert_eq!(instructions.as_deref(), Some("How was it?"));
    assert_eq!(
        criteria.keys().cloned().collect::<Vec<String>>(),
        vec![String::from("polite"), String::from("blunt")],
        "options key an object in the order the author listed them"
    );
    assert_eq!(criteria["polite"], json!("Courteous"));
    assert_eq!(
        criteria["blunt"],
        json!(null),
        "an absent description stays a null criterion"
    );

    let ClassifyEvaluationQuestion::Score { levels, .. } = &questions[1].1 else {
        panic!("the second question is a score question")
    };

    assert_eq!(
        *levels,
        vec![
            Value::String("Needs work".into()),
            Value::String("good".into())
        ],
        "a level reads its description, falling back to the name the editor seeds"
    );

    let ClassifyEvaluationQuestion::Boolean { instructions } = &questions[2].1 else {
        panic!("the third question is a boolean question")
    };

    assert_eq!(instructions.as_deref(), Some("Is it angry?"));
}

#[test]
fn a_classify_step_answers_a_question_it_cannot_describe() {
    let (_, questions) = classify_ready(classify_state_and_rows(vec![classify_question_of(
        json!("tone"),
        json!("choice"),
        json!(null),
        json!([option("polite", None)]),
    )]));

    let ClassifyEvaluationQuestion::Choice { instructions, .. } = &questions[0].1 else {
        panic!("the question is a choice question")
    };

    assert_eq!(
        instructions.as_ref(),
        None,
        "instructions the author never typed are absent, not empty"
    );
}

#[test]
fn a_classify_step_refuses_a_question_without_a_name() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!(""),
            json!("boolean"),
            json!("Is it angry?"),
            json!([])
        )])),
        CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE
    );
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!(null),
            json!("boolean"),
            json!("Is it angry?"),
            json!([])
        )])),
        CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE
    );
}

#[test]
fn a_classify_step_refuses_two_questions_sharing_a_name() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![
            classify_question_of(
                json!("tone"),
                json!("boolean"),
                json!("Is it angry?"),
                json!([])
            ),
            classify_question_of(
                json!("tone"),
                json!("boolean"),
                json!("Is it calm?"),
                json!([])
            ),
        ])),
        classify_duplicate_question_message("tone")
    );
}

#[test]
fn a_classify_step_refuses_a_repeated_choice_option() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("tone"),
            json!("choice"),
            json!("How was it?"),
            json!([option("polite", None), option("polite", Some("twice"))]),
        )])),
        classify_duplicate_option_message("tone", "polite")
    );
}

#[test]
fn a_classify_step_keys_an_unnamed_option_and_refuses_its_repeat() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("tone"),
            json!("choice"),
            json!("How was it?"),
            json!([
                { "id": "11111111-1111-4111-8111-111111111111" },
                { "id": "22222222-2222-4222-8222-222222222222" }
            ]),
        )])),
        classify_duplicate_option_message("tone", "undefined"),
        "a missing option name becomes the undefined key, and a repeat would drop one option"
    );
}

#[test]
fn a_classify_step_refuses_a_question_without_instructions() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("tone"),
            json!("choice"),
            json!(""),
            json!([option("polite", None)])
        )])),
        classify_missing_instructions_message("tone")
    );
}

#[test]
fn a_classify_step_refuses_a_choice_without_options() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("tone"),
            json!("choice"),
            json!("How was it?"),
            json!([])
        )])),
        classify_no_options_message("tone")
    );
}

#[test]
fn a_classify_step_refuses_a_score_rubric_below_two_levels() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("quality"),
            json!("score"),
            json!("Score the thread"),
            json!([option("good", None)])
        )])),
        classify_score_levels_message("quality")
    );

    let (_, questions) = classify_ready(classify_state_and_rows(vec![classify_question_of(
        json!("quality"),
        json!("score"),
        json!("Score the thread"),
        json!([option("good", None), option("great", None)]),
    )]));

    let ClassifyEvaluationQuestion::Score { levels, .. } = &questions[0].1 else {
        panic!("the question is a score question")
    };

    assert_eq!(
        levels.len(),
        2,
        "two levels is the floor the reference accepts"
    );
}

#[test]
fn a_classify_step_refuses_a_type_it_cannot_build() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("quality"),
            json!("sentiment"),
            json!("How did it read?"),
            json!([])
        )])),
        classify_question_type_message("quality", Some("sentiment"))
    );
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![classify_question_of(
            json!("quality"),
            json!(null),
            json!("How did it read?"),
            json!([])
        )])),
        classify_question_type_message("quality", None)
    );
}

#[test]
fn a_classify_step_refuses_an_empty_question_list() {
    assert_eq!(
        classify_refusal(classify_state_and_rows(vec![])),
        CLASSIFY_NO_QUESTION_MESSAGE
    );
    assert_eq!(
        classify_refusal(json!({ "state": "An inbound support email." })),
        CLASSIFY_NO_QUESTION_MESSAGE
    );
}

#[test]
fn a_classify_step_builds_every_question_before_asserting_their_shape() {
    let refusal = classify_refusal(classify_state_and_rows(vec![
        classify_question_of(json!("tone"), json!("choice"), json!(""), json!([])),
        classify_question_of(
            json!(""),
            json!("boolean"),
            json!("Is it angry?"),
            json!([]),
        ),
    ]));

    assert_eq!(
        refusal, CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE,
        "the reference names every question before it checks what they ask"
    );

    let second = classify_refusal(classify_state_and_rows(vec![
        classify_question_of(
            json!("tone"),
            json!("choice"),
            json!("How was it?"),
            json!([]),
        ),
        classify_question_of(
            json!("quality"),
            json!("score"),
            json!("Score it"),
            json!([option("good", None)]),
        ),
    ]));

    assert_eq!(
        second,
        classify_no_options_message("tone"),
        "shape assertions walk the questions in the order the author wrote them"
    );
}

#[test]
fn a_classify_step_refuses_a_step_of_another_type() {
    let error = classify_input(&calendar_step(calendar_base()), &trigger_context())
        .expect_err("a calendar step is not a classify step");

    assert_eq!(error.message, CLASSIFY_NOT_A_CLASSIFY_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);

    let missing_type = classify_input(
        &json!({ "id": "classify-1", "name": "Classify", "settings": { "input": {} } }),
        &trigger_context(),
    )
    .expect_err("a step without an action type cannot run");

    assert_eq!(missing_type.message, "Step has no action type");
    assert_eq!(
        missing_type.code,
        WorkflowStepExecutorErrorCode::InvalidStepType
    );
}

const AGENT_MEMBER: &str = "0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a";
const AGENT_ID: &str = "0b0b0b0b-0b0b-4b0b-8b0b-0b0b0b0b0b0b";

fn agent_step_of(input: Value) -> Value {
    step("AI_AGENT", "Summarise the thread", input)
}

fn agent_input_of(input: Value) -> super::exec::AiAgentInput {
    ai_agent_input(&agent_step_of(input), &trigger_context()).expect("the step is an agent step")
}

fn agent_refusal(input: Value) -> String {
    match ai_agent_plan(&agent_input_of(input)) {
        AiAgentPlan::Refused(message) => message,
        AiAgentPlan::Ready {
            persona,
            prompt,
            can_ask_humans,
        } => panic!("the step accepted {persona:?} with {prompt:?} and {can_ask_humans}"),
    }
}

fn agent_ready(input: Value) -> (AiAgentPersona, Option<Value>, bool) {
    match ai_agent_plan(&agent_input_of(input)) {
        AiAgentPlan::Ready {
            persona,
            prompt,
            can_ask_humans,
        } => (persona, prompt, can_ask_humans),
        AiAgentPlan::Refused(message) => panic!("the step refused with {message}"),
    }
}

fn scope(object_ids: &[&str], field_ids: &[&str]) -> Value {
    json!({
        "objectPermissions": object_ids
            .iter()
            .map(|id| json!({ "objectUniversalIdentifier": id, "canRead": true }))
            .collect::<Vec<Value>>(),
        "fieldPermissions": field_ids
            .iter()
            .map(|id| json!({ "fieldUniversalIdentifier": id, "canRead": true }))
            .collect::<Vec<Value>>()
    })
}

#[test]
fn an_agent_step_names_the_step_with_nothing_to_answer() {
    assert_eq!(
        agent_refusal(json!({})),
        ai_agent_no_prompt_message("Summarise the thread"),
        "a step without an agent has nothing for the model to answer"
    );

    let blank = agent_step_of(json!({ "prompt": "   " }));
    let error = ai_agent_input(&blank, &trigger_context()).expect("the step is an agent step");

    assert_eq!(
        ai_agent_plan(&error),
        AiAgentPlan::Refused(ai_agent_no_prompt_message("Summarise the thread")),
        "a prompt of spaces renders as nothing to answer"
    );

    let unnamed = json!({
        "id": STEP_ID,
        "type": "AI_AGENT",
        "valid": true,
        "settings": { "input": {} }
    });
    let input = ai_agent_input(&unnamed, &trigger_context()).expect("the step is an agent step");

    assert_eq!(
        ai_agent_plan(&input),
        AiAgentPlan::Refused(ai_agent_no_prompt_message("undefined")),
        "a step without a name is named the way the template string reads it"
    );
}

#[test]
fn a_generate_step_refuses_a_conversation_it_cannot_keep() {
    assert_eq!(
        agent_refusal(json!({ "prompt": "Summarise", "humanInputInstructions": "Ask the owner" })),
        AI_AGENT_GENERATE_CONVERSATION_MESSAGE,
        "only a step with an agent can stop for a person"
    );

    assert_eq!(
        agent_refusal(json!({
            "prompt": "Summarise",
            "conversation": { "scope": "RUN" }
        })),
        AI_AGENT_GENERATE_CONVERSATION_MESSAGE,
        "a conversation setting needs an agent to keep it"
    );

    let (persona, prompt, can_ask_humans) = agent_ready(json!({
        "prompt": "Summarise",
        "humanInputInstructions": "   ",
        "conversation": null
    }));

    assert_eq!(
        persona,
        AiAgentPersona::Inline {
            instructions: String::new(),
            model_id: String::from(AI_AGENT_AUTO_MODEL_ID)
        },
        "the step runs on the workspace default model with no instructions of its own"
    );
    assert_eq!(prompt, Some(json!("Summarise")));
    assert!(
        !can_ask_humans,
        "blank strings are what the builder stores for an unset field, so they configure nothing"
    );
}

#[test]
fn a_generate_step_refuses_a_scope_that_names_an_object_twice() {
    assert_eq!(
        agent_refusal(json!({
            "prompt": "Summarise",
            "scope": scope(&["Person", "Person"], &[])
        })),
        AI_AGENT_SCOPE_REPEATED_MESSAGE,
        "a repeated entry leaves the permission that applies ambiguous"
    );

    assert_eq!(
        agent_refusal(json!({
            "prompt": "Summarise",
            "scope": scope(&[], &["name", "name"])
        })),
        AI_AGENT_SCOPE_REPEATED_MESSAGE,
        "fields are named once too"
    );

    assert_eq!(
        agent_refusal(json!({
            "humanInputInstructions": "Ask the owner",
            "scope": scope(&["Person", "Person"], &[])
        })),
        AI_AGENT_GENERATE_CONVERSATION_MESSAGE,
        "the conversation setting is checked before the permissions"
    );

    let (persona, _, _) = agent_ready(json!({
        "prompt": "Summarise",
        "scope": scope(&["Person", "Company"], &["name", "email"])
    }));

    assert!(
        matches!(persona, AiAgentPersona::Inline { .. }),
        "a scope naming each entry once is a usable permission list"
    );
}

#[test]
fn an_agent_step_refuses_instructions_set_on_the_step() {
    for (key, value) in [
        ("instructions", json!("Be brief")),
        ("modelId", json!("gpt")),
        ("modelConfiguration", json!({ "temperature": 0.2 })),
        ("scope", scope(&["Person"], &[])),
    ] {
        let mut input = json!({ "agentId": AGENT_ID, "prompt": "Summarise" });

        input
            .as_object_mut()
            .expect("an object fixture")
            .insert(String::from(key), value);

        assert_eq!(
            agent_refusal(input),
            AI_AGENT_INLINE_CONFIG_MESSAGE,
            "the agent supplies {key}, so a step cannot also set it"
        );
    }

    assert_eq!(
        agent_refusal(json!({ "agentId": " ", "instructions": "Be brief" })),
        AI_AGENT_INLINE_CONFIG_MESSAGE,
        "an agent id of spaces still names an agent, so the inline check applies"
    );

    let (persona, prompt, _) = agent_ready(json!({ "agentId": AGENT_ID, "prompt": "Summarise" }));

    assert_eq!(
        persona,
        AiAgentPersona::Agent {
            agent_id: String::from(AGENT_ID)
        }
    );
    assert_eq!(prompt, Some(json!("Summarise")));
}

#[test]
fn an_agent_step_answers_a_human_only_when_told_how() {
    let (persona, prompt, can_ask_humans) = agent_ready(json!({
        "agentId": AGENT_ID,
        "humanInputInstructions": "Ask the owner before sending"
    }));

    assert_eq!(
        persona,
        AiAgentPersona::Agent {
            agent_id: String::from(AGENT_ID)
        }
    );
    assert!(
        can_ask_humans,
        "an agent step keeps the human-input instructions of the conversation"
    );
    assert_eq!(
        prompt, None,
        "an agent step opens its conversation without a first message"
    );
}

#[test]
fn an_agent_step_refuses_a_recipient_that_is_not_a_workspace_member() {
    for recipient in [
        json!("the-ops-room"),
        json!(5),
        json!({ "id": AGENT_MEMBER }),
    ] {
        let error = ai_agent_input(
            &agent_step_of(json!({
                "agentId": AGENT_ID,
                "prompt": "Summarise",
                "workspaceMemberId": recipient
            })),
            &trigger_context(),
        )
        .expect_err("a recipient that is not a member id is refused");

        assert_eq!(error.message, AI_AGENT_RECIPIENT_MESSAGE);
        assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepInput);
    }

    let version_seven = ai_agent_input(
        &agent_step_of(json!({
            "agentId": AGENT_ID,
            "prompt": "Summarise",
            "workspaceMemberId": "0a0a0a0a-0a0a-7a0a-8a0a-0a0a0a0a0a0a"
        })),
        &trigger_context(),
    )
    .expect_err("the reference accepts only the uuid versions it can store");

    assert_eq!(version_seven.message, AI_AGENT_RECIPIENT_MESSAGE);

    let (persona, _, _) = agent_ready(json!({
        "agentId": AGENT_ID,
        "prompt": "Summarise",
        "workspaceMemberId": ""
    }));

    assert!(
        matches!(persona, AiAgentPersona::Agent { .. }),
        "an empty recipient is the workflow creator, which needs no member id"
    );

    let both = ai_agent_input(
        &agent_step_of(json!({
            "agentId": AGENT_ID,
            "prompt": "Summarise",
            "instructions": "Be brief",
            "workspaceMemberId": "the-ops-room"
        })),
        &trigger_context(),
    )
    .expect_err("the recipient is read before the step configuration");

    assert_eq!(
        both.message, AI_AGENT_RECIPIENT_MESSAGE,
        "a bad recipient is reported before the inline config it hides"
    );
}

#[test]
fn an_agent_step_hands_the_runner_what_the_author_configured() {
    let (persona, prompt, can_ask_humans) = agent_ready(json!({
        "prompt": "Summarise",
        "instructions": "Be brief",
        "modelId": "gemini-2.5-flash"
    }));

    assert_eq!(
        persona,
        AiAgentPersona::Inline {
            instructions: String::from("Be brief"),
            model_id: String::from("gemini-2.5-flash")
        },
        "a step without an agent runs with the instructions and model set on the step"
    );
    assert_eq!(prompt, Some(json!("Summarise")));
    assert!(!can_ask_humans);
}

#[test]
fn an_agent_step_reads_a_recipient_and_prompt_a_previous_step_rendered() {
    let rendered = json!({
        "boot": {
            "member": AGENT_MEMBER,
            "brief": "Summarise this thread",
            "blank": "   "
        }
    });
    let input = ai_agent_input(
        &agent_step_of(json!({
            "agentId": AGENT_ID,
            "prompt": "{{boot.brief}}",
            "workspaceMemberId": "{{boot.member}}"
        })),
        &rendered,
    )
    .expect("the step is an agent step");

    assert_eq!(
        ai_agent_plan(&input),
        AiAgentPlan::Ready {
            persona: AiAgentPersona::Agent {
                agent_id: String::from(AGENT_ID)
            },
            can_ask_humans: false,
            prompt: Some(json!("Summarise this thread"))
        },
        "the rendered member id is the recipient the step is checked against"
    );

    let unrendered = ai_agent_input(
        &agent_step_of(json!({
            "agentId": "{{boot.member}}",
            "prompt": "Summarise"
        })),
        &rendered,
    )
    .expect("the step is an agent step");

    assert_eq!(
        unrendered.agent_id.as_deref(),
        Some("{{boot.member}}"),
        "only the recipient, its conversation and the prompt are rendered for an agent step"
    );

    let blank_prompt = ai_agent_input(
        &agent_step_of(json!({ "prompt": "{{boot.blank}}" })),
        &rendered,
    )
    .expect("the step is an agent step");

    assert!(
        blank_prompt.is_prompt_empty(),
        "a prompt that renders to spaces leaves nothing for the step to answer"
    );

    let absent = ai_agent_input(
        &agent_step_of(json!({
            "agentId": AGENT_ID,
            "prompt": "Summarise",
            "workspaceMemberId": "{{boot.nobody}}"
        })),
        &rendered,
    )
    .expect("a recipient that renders to nothing is the workflow creator");

    assert_eq!(absent.prompt, Some(json!("Summarise")));

    let wrong_recipient = ai_agent_input(
        &agent_step_of(json!({
            "agentId": AGENT_ID,
            "prompt": "Summarise",
            "workspaceMemberId": "{{boot.brief}}"
        })),
        &rendered,
    )
    .expect_err("a rendered value is checked as if the author had typed it");

    assert_eq!(wrong_recipient.message, AI_AGENT_RECIPIENT_MESSAGE);
}

#[test]
fn an_agent_step_refuses_a_step_of_another_type() {
    let error = ai_agent_input(
        &classify_step(classify_state_and_rows(vec![])),
        &trigger_context(),
    )
    .expect_err("a classify step is not an agent step");

    assert_eq!(error.message, AI_AGENT_NOT_AN_AGENT_ACTION);
    assert_eq!(error.code, WorkflowStepExecutorErrorCode::InvalidStepType);

    let missing_type = ai_agent_input(
        &json!({ "id": STEP_ID, "name": "Summarise", "settings": { "input": {} } }),
        &trigger_context(),
    )
    .expect_err("a step without an action type cannot run");

    assert_eq!(missing_type.message, "Step has no action type");
    assert_eq!(
        missing_type.code,
        WorkflowStepExecutorErrorCode::InvalidStepType
    );
}

const LOGIC_FUNCTION_ID: &str = "1a1a1a1a-1a1a-4a1a-8a1a-1a1a1a1a1a1a";

fn code_step(input: Value) -> Value {
    step("CODE", "Run some code", input)
}

fn logic_function_step(input: Value) -> Value {
    step("LOGIC_FUNCTION", "Run the helper", input)
}

fn code_call(input: Value) -> DisabledDriverCall {
    code_step_plan(&code_step(input), &trigger_context()).expect("the step should reach the driver")
}

fn code_refusal(input: Value) -> super::error::WorkflowStepExecutorError {
    code_step_plan(&code_step(input), &trigger_context())
        .expect_err("the step should refuse before the driver")
}

fn logic_function_call(input: Value) -> DisabledDriverCall {
    logic_function_step_plan(&logic_function_step(input), &trigger_context())
        .expect("the step should reach the driver")
}

fn logic_function_refusal(input: Value) -> super::error::WorkflowStepExecutorError {
    logic_function_step_plan(&logic_function_step(input), &trigger_context())
        .expect_err("the step should refuse before the driver")
}

#[test]
fn a_code_step_with_source_refuses_at_the_transpile_driver() {
    let source = "export const main = async () => 1;";
    let call = code_call(json!({ "code": source }));

    assert_eq!(
        call,
        DisabledDriverCall::Transpile { payload: None },
        "a step with inline code is built before it is run"
    );
    assert_eq!(
        disabled_driver_message(&call),
        LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE,
        "the build refusal names transpilation"
    );

    let empty = code_call(json!({ "code": "" }));

    assert_eq!(
        empty,
        DisabledDriverCall::Transpile { payload: None },
        "an empty source is still a source the step asks the driver to build"
    );
}

#[test]
fn a_code_step_resolves_only_the_payload_it_hands_the_function() {
    let call = code_call(json!({
        "code": "{{trigger.object.id}}",
        "logicFunctionInput": { "record": "{{trigger.object.id}}" }
    }));

    assert_eq!(
        call,
        DisabledDriverCall::Transpile {
            payload: Some(json!({ "record": "company-id" }))
        },
        "the step input is resolved while the inline source stays verbatim"
    );

    let absent = code_call(json!({ "code": "x", "logicFunctionInput": null }));

    assert_eq!(
        absent,
        DisabledDriverCall::Transpile { payload: None },
        "a null payload is the same as no payload for the disabled driver"
    );
}

#[test]
fn a_code_step_without_source_runs_the_named_logic_function() {
    let call = code_call(json!({ "logicFunctionId": LOGIC_FUNCTION_ID }));

    assert_eq!(
        call,
        DisabledDriverCall::Execute {
            logic_function_id: LOGIC_FUNCTION_ID.to_string(),
            payload: None,
        },
        "a run from before the inline-code sources still names its function"
    );
    assert_eq!(
        disabled_driver_message(&call),
        LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE,
        "an existing function is refused at execution, not at the build"
    );

    let null_source = code_call(json!({
        "code": null,
        "logicFunctionId": LOGIC_FUNCTION_ID,
        "logicFunctionInput": { "a": 1 }
    }));

    assert_eq!(
        null_source,
        DisabledDriverCall::Execute {
            logic_function_id: LOGIC_FUNCTION_ID.to_string(),
            payload: Some(json!({ "a": 1 })),
        },
        "a source cleared to null is not a defined source"
    );
}

#[test]
fn a_code_step_with_neither_source_nor_function_refuses_its_input() {
    for input in [
        json!({}),
        json!({ "logicFunctionId": "" }),
        json!({ "logicFunctionId": 12 }),
        json!({ "logicFunctionId": { "id": LOGIC_FUNCTION_ID } }),
        json!({ "code": null, "logicFunctionId": null }),
    ] {
        let error = code_refusal(input.clone());

        assert_eq!(
            error.message, CODE_WITHOUT_SOURCE_MESSAGE,
            "{input} leaves the step with nothing to run"
        );
        assert_eq!(
            error.code,
            WorkflowStepExecutorErrorCode::InvalidStepInput,
            "{input} is a bad step input rather than a bad step type"
        );
    }
}

#[test]
fn a_logic_function_step_refuses_at_the_execute_driver() {
    let call = logic_function_call(json!({
        "logicFunctionId": LOGIC_FUNCTION_ID,
        "logicFunctionInput": { "record": "{{trigger.object.id}}" }
    }));

    assert_eq!(
        call,
        DisabledDriverCall::Execute {
            logic_function_id: LOGIC_FUNCTION_ID.to_string(),
            payload: Some(json!({ "record": "company-id" })),
        },
        "the whole step input goes through the variable resolver"
    );
    assert_eq!(
        disabled_driver_message(&call),
        LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE
    );
}

#[test]
fn a_logic_function_step_names_the_function_it_cannot_find() {
    assert_eq!(
        logic_function_refusal(json!({})).message,
        logic_function_not_found_message(None),
        "a step without an id names the value the template string reads"
    );
    assert_eq!(
        logic_function_not_found_message(None),
        "Logic function with id undefined not found"
    );

    for (input, rendered) in [
        (json!({ "logicFunctionId": null }), "null"),
        (json!({ "logicFunctionId": "" }), ""),
        (json!({ "logicFunctionId": 42 }), "42"),
        (json!({ "logicFunctionId": true }), "true"),
        (
            json!({ "logicFunctionId": { "id": LOGIC_FUNCTION_ID } }),
            "[object Object]",
        ),
        (json!({ "logicFunctionId": [1, null, "a"] }), "1,,a"),
    ] {
        let error = logic_function_refusal(input.clone());

        assert_eq!(
            error.message,
            format!("Logic function with id {rendered} not found"),
            "{input} cannot match a stored function"
        );
        assert_eq!(
            error.code,
            WorkflowStepExecutorErrorCode::InvalidStepType,
            "{input} is the type the executor refuses"
        );
    }
}

#[test]
fn a_step_of_another_type_is_not_a_code_or_logic_function_step() {
    let not_code = code_step_plan(
        &step("HTTP_REQUEST", "Call an api", json!({ "code": "x" })),
        &trigger_context(),
    )
    .expect_err("an http step is not a code step");

    assert_eq!(not_code.message, CODE_NOT_A_CODE_ACTION);
    assert_eq!(
        not_code.code,
        WorkflowStepExecutorErrorCode::InvalidStepType
    );

    let not_logic_function = logic_function_step_plan(
        &step("CODE", "Run some code", json!({ "code": "x" })),
        &trigger_context(),
    )
    .expect_err("a code step is not a logic function step");

    assert_eq!(
        not_logic_function.message,
        LOGIC_FUNCTION_NOT_A_LOGIC_FUNCTION_ACTION
    );
    assert_eq!(
        not_logic_function.code,
        WorkflowStepExecutorErrorCode::InvalidStepType
    );

    let missing_type = code_step_plan(
        &json!({ "id": STEP_ID, "name": "Run some code", "settings": { "input": {} } }),
        &trigger_context(),
    )
    .expect_err("a step without an action type cannot run");

    assert_eq!(missing_type.message, "Step has no action type");
    assert_eq!(
        missing_type.code,
        WorkflowStepExecutorErrorCode::InvalidStepType
    );
}

#[test]
fn the_disabled_driver_refusal_text_matches_the_reference() {
    assert_eq!(
        LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE,
        "Logic function transpilation is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable."
    );
    assert_eq!(
        LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE,
        "Logic function execution is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable."
    );
    assert_eq!(
        CODE_NOT_A_CODE_ACTION, "Step is not a code action",
        "the guard keeps the reference wording"
    );
    assert_eq!(
        LOGIC_FUNCTION_NOT_A_LOGIC_FUNCTION_ACTION,
        "Step is not a logic function action"
    );
    assert_eq!(
        CODE_WITHOUT_SOURCE_MESSAGE,
        "Code step has neither code nor a logic function"
    );
}
