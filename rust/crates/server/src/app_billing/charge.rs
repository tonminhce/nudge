use axum::body::Body;
use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use chrono::Utc;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::routes::discovery::nest_not_found;
use crate::state::AppState;

use super::application_token_required;
use super::bad_request;
use super::bad_request_messages;
use super::billing_enabled;
use super::credits::app_limits;
use super::credits::counters_for;
use super::credits::debit_counters;
use super::credits::matching_limits;
use super::credits::usage_spenders;
use super::credits::AppCounter;
use super::forbidden_resource;
use super::guard;
use super::json_document;
use super::not_found_exception;
use super::principal_refused;
use super::throttle::throttle_or_throw;
use super::throttle::CHARGE_BUCKET;
use super::Guard;
use super::Principal;
use super::BODY_LIMIT;

pub const MAX_CREDITS_USED_MICRO: i64 = 1_000_000_000;
pub const MAX_QUANTITY: i64 = 10_000;
pub const DEFAULT_APP_USAGE_OPERATION_TYPE: &str = "APP_OPERATION";

pub const USAGE_OPERATION_TYPES: [&str; 8] = [
    "AI_CHAT_TOKEN",
    "AI_WORKFLOW_TOKEN",
    "WORKFLOW_EXECUTION",
    "CODE_EXECUTION",
    "WEB_SEARCH",
    "CALL_RECORDING",
    "EMAIL_SEND",
    "APP_OPERATION",
];

const DECLARED_FIELDS: [&str; 6] = [
    "creditsUsedMicro",
    "quantity",
    "operation",
    "operationType",
    "resourceContext",
    "userWorkspaceId",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charge {
    pub credits_used_micro: i64,
    pub quantity: i64,
    pub operation: Option<String>,
    pub operation_type: Option<String>,
    pub resource_context: Option<String>,
    pub user_workspace_id: Option<String>,
}

pub enum Admission {
    Denied(Response),
    Accepted(Principal, Charge),
}

pub async fn route(State(state): State<AppState>, request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    let method = parts.method.clone();

    if method != Method::POST {
        return nest_not_found(&method, parts.uri.path());
    }

    let raw = axum::body::to_bytes(body, BODY_LIMIT)
        .await
        .unwrap_or_default();
    let document = json_document(&raw);
    let (principal, charge) = match charge_admission(
        guard(&state, &mut parts).await,
        &document,
        billing_enabled(&state).await,
    ) {
        Admission::Denied(denial) => return denial,
        Admission::Accepted(principal, charge) => (principal, charge),
    };

    if let Err(denial) = throttle_or_throw(
        &state,
        principal.workspace_id,
        principal.application_id,
        CHARGE_BUCKET,
    )
    .await
    {
        return *denial;
    }

    let operations = billable_operations(
        &state.core_pool,
        principal.workspace_id,
        principal.application_id,
    )
    .await;
    let operation_type = match resolve_operation(&charge, operations.as_ref()) {
        Ok(operation_type) => operation_type,
        Err(denial) => return *denial,
    };
    let attributed = attributed_user_workspace_id(&state, &principal, &charge).await;
    let spenders = usage_spenders(&principal, attributed);
    let limits = app_limits(&state.core_pool, principal.workspace_id).await;
    let matched = matching_limits(&limits, &spenders, operation_type);
    let counters = counters_for(principal.workspace_id, &matched, Utc::now());
    let debits: Vec<(AppCounter, i64)> = counters
        .iter()
        .filter_map(|counter| {
            let amount = debit_amount(counter, operation_type, &charge);

            (amount > 0).then(|| (counter.clone(), amount))
        })
        .collect();

    tracing::info!(
        resource_context = charge.resource_context.as_deref().unwrap_or_default(),
        "App charge from applicationId={} workspaceId={}: {} micro-credits ({} {}, {})",
        principal.application_id,
        principal.workspace_id,
        charge.credits_used_micro,
        charge.quantity,
        unit_for(operation_type),
        operation_type,
    );
    debit_counters(&state, &debits).await;

    no_content()
}

pub(crate) fn charge_admission(guard: Guard, document: &Value, billing_enabled: bool) -> Admission {
    let principal = match guard {
        Guard::Anonymous => return Admission::Denied(forbidden_resource()),
        Guard::PrincipalRefused => return Admission::Denied(principal_refused()),
        Guard::RequiresApplicationToken => None,
        Guard::Application(principal) => Some(principal),
    };

    if let Some(denial) = validation_denial(document) {
        return Admission::Denied(denial);
    }

    if !billing_enabled {
        return Admission::Denied(not_found_exception());
    }

    let Some(principal) = principal else {
        return Admission::Denied(application_token_required());
    };

    Admission::Accepted(principal, charge_of(document))
}

pub(crate) fn validation_denial(document: &Value) -> Option<Response> {
    let mut messages: Vec<String> = document
        .as_object()
        .into_iter()
        .flat_map(|object| object.keys())
        .filter(|key| !DECLARED_FIELDS.contains(&key.as_str()))
        .map(|key| format!("property {key} should not exist"))
        .collect();

    messages.extend(integer_messages(
        "creditsUsedMicro",
        declared_field(document, "creditsUsedMicro"),
        0,
        MAX_CREDITS_USED_MICRO,
    ));
    messages.extend(integer_messages(
        "quantity",
        declared_field(document, "quantity"),
        1,
        MAX_QUANTITY,
    ));

    if optional_field(document, "operation").is_some_and(|value| !value.is_string()) {
        messages.push("operation must be a string".to_string());
    }

    if let Some(value) = optional_field(document, "operationType") {
        if !value
            .as_str()
            .is_some_and(|value| USAGE_OPERATION_TYPES.contains(&value))
        {
            messages.push(format!(
                "operationType must be one of the following values: {}",
                USAGE_OPERATION_TYPES.join(", ")
            ));
        }
    }

    if optional_field(document, "resourceContext").is_some_and(|value| !value.is_string()) {
        messages.push("resourceContext must be a string".to_string());
    }

    if optional_field(document, "userWorkspaceId").is_some_and(|value| !is_uuid_text(value)) {
        messages.push("userWorkspaceId must be a UUID".to_string());
    }

    if messages.is_empty() {
        return None;
    }

    Some(bad_request_messages(&messages))
}

fn declared_field<'a>(document: &'a Value, name: &str) -> Option<&'a Value> {
    document.as_object().and_then(|object| object.get(name))
}

fn optional_field<'a>(document: &'a Value, name: &str) -> Option<&'a Value> {
    declared_field(document, name).filter(|value| !value.is_null())
}

fn integer_messages(property: &str, value: Option<&Value>, min: i64, max: i64) -> Vec<String> {
    let number = value.and_then(Value::as_f64);
    let mut messages = Vec::new();

    if !number.is_some_and(|value| value <= max as f64) {
        messages.push(format!("{property} must not be greater than {max}"));
    }

    if !number.is_some_and(|value| value >= min as f64) {
        messages.push(format!("{property} must not be less than {min}"));
    }

    if !number.is_some_and(|value| value.fract() == 0.0) {
        messages.push(format!("{property} must be an integer number"));
    }

    messages
}

fn is_uuid_text(value: &Value) -> bool {
    let Some(text) = value.as_str() else {
        return false;
    };
    let groups: Vec<&str> = text.split('-').collect();

    groups.len() == 5
        && groups
            .iter()
            .zip([8_usize, 4, 4, 4, 12])
            .all(|(group, length)| {
                group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
}

pub(crate) fn charge_of(document: &Value) -> Charge {
    let integer = |name: &str| {
        declared_field(document, name)
            .and_then(Value::as_f64)
            .unwrap_or_default() as i64
    };
    let text = |name: &str| {
        optional_field(document, name)
            .and_then(Value::as_str)
            .map(str::to_string)
    };

    Charge {
        credits_used_micro: integer("creditsUsedMicro"),
        quantity: integer("quantity"),
        operation: text("operation"),
        operation_type: text("operationType"),
        resource_context: text("resourceContext"),
        user_workspace_id: text("userWorkspaceId"),
    }
}

fn known_operation(name: &str) -> Option<&'static str> {
    USAGE_OPERATION_TYPES
        .iter()
        .copied()
        .find(|declared| *declared == name)
}

pub(crate) fn resolve_operation(
    charge: &Charge,
    operations: Option<&Value>,
) -> Result<&'static str, Box<Response>> {
    let Some(operation) = charge.operation.as_deref() else {
        return Ok(charge
            .operation_type
            .as_deref()
            .and_then(known_operation)
            .unwrap_or(DEFAULT_APP_USAGE_OPERATION_TYPE));
    };

    let Some(entry) = operations
        .and_then(|operations| operations.get(operation))
        .filter(|entry| !entry.is_null())
    else {
        return Err(Box::new(bad_request(&format!(
            "Application declares no billable operation named \"{operation}\"."
        ))));
    };

    match entry.get("operationType") {
        None | Some(Value::Null) => Ok(DEFAULT_APP_USAGE_OPERATION_TYPE),
        Some(Value::String(declared)) => known_operation(declared).ok_or_else(|| {
            Box::new(bad_request(&format!(
                "Billable operation \"{operation}\" declares an unknown operationType."
            )))
        }),
        Some(_) => Err(Box::new(bad_request(&format!(
            "Billable operation \"{operation}\" declares an unknown operationType."
        )))),
    }
}

pub fn unit_for(operation_type: &str) -> &'static str {
    match operation_type {
        "AI_CHAT_TOKEN" | "AI_WORKFLOW_TOKEN" => "TOKEN",
        "CALL_RECORDING" => "MINUTE",
        _ => "INVOCATION",
    }
}

pub(crate) fn debit_amount(counter: &AppCounter, operation_type: &str, charge: &Charge) -> i64 {
    match counter.unit.as_str() {
        "USER_CREDIT" => 0,
        "CREDIT" => charge.credits_used_micro,
        unit if unit == unit_for(operation_type) => charge.quantity,
        _ => 0,
    }
}

pub(crate) async fn billable_operations(
    pool: &sqlx::PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Option<Value> {
    let row = sqlx::query(
        "SELECT billing FROM core.application WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .ok()??;

    row.try_get::<Value, _>("billing")
        .ok()?
        .get("operations")
        .filter(|operations| operations.is_object())
        .cloned()
}

pub(crate) async fn attributed_user_workspace_id(
    state: &AppState,
    principal: &Principal,
    charge: &Charge,
) -> Option<Uuid> {
    if let Some(user_workspace_id) = principal.user_workspace_id {
        return Some(user_workspace_id);
    }

    let requested = charge.user_workspace_id.as_deref()?;
    let parsed = Uuid::parse_str(requested).ok()?;
    let found = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM core.\"userWorkspace\" WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(parsed)
    .bind(principal.workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .ok()
    .flatten();

    found.filter(|found| found == &parsed)
}

fn no_content() -> Response {
    Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(Body::empty())
        .expect("a no content response")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(json: &str) -> Value {
        serde_json::from_str(json).expect("json body")
    }

    async fn messages(document: &Value) -> Vec<String> {
        let denial = validation_denial(document).expect("a validation denial");

        assert_eq!(denial.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            denial.headers()[axum::http::header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        let bytes = axum::body::to_bytes(denial.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();
        let body: Value = serde_json::from_slice(&bytes).expect("json body");

        assert_eq!(body["error"], "Bad Request");
        assert_eq!(body["statusCode"], 400);

        body["message"]
            .as_array()
            .expect("message array")
            .iter()
            .map(|value| value.as_str().expect("message text").to_string())
            .collect()
    }

    #[tokio::test]
    async fn the_declared_body_needs_no_validation_message() {
        assert!(validation_denial(&body(
            "{\"creditsUsedMicro\":0,\"quantity\":1,\"operationType\":\"AI_CHAT_TOKEN\"}"
        ))
        .is_none());
        assert!(
            validation_denial(&body("{\"creditsUsedMicro\":1000000,\"quantity\":10000}")).is_none()
        );
    }

    #[tokio::test]
    async fn an_unknown_key_is_rejected_in_body_order_before_the_range_checks() {
        let messages = messages(&body("{\"zeta\":1,\"creditsUsedMicro\":5,\"alpha\":2}")).await;

        assert_eq!(
            messages,
            vec![
                "property zeta should not exist",
                "property alpha should not exist",
                "quantity must not be greater than 10000",
                "quantity must not be less than 1",
                "quantity must be an integer number",
            ]
        );
    }

    #[tokio::test]
    async fn a_missing_required_key_reports_every_declared_constraint() {
        let messages = messages(&body("{}")).await;

        assert_eq!(
            messages,
            vec![
                "creditsUsedMicro must not be greater than 1000000000",
                "creditsUsedMicro must not be less than 0",
                "creditsUsedMicro must be an integer number",
                "quantity must not be greater than 10000",
                "quantity must not be less than 1",
                "quantity must be an integer number",
            ]
        );
    }

    #[tokio::test]
    async fn a_null_required_key_reports_the_same_constraints_as_an_absent_one() {
        assert_eq!(
            messages(&body("{\"creditsUsedMicro\":null,\"quantity\":null}")).await,
            messages(&body("{}")).await
        );
    }

    #[tokio::test]
    async fn a_non_integer_number_reports_only_the_integer_rule() {
        let messages = messages(&body("{\"creditsUsedMicro\":\"5\",\"quantity\":1.5}")).await;

        assert_eq!(
            messages,
            vec![
                "creditsUsedMicro must not be greater than 1000000000",
                "creditsUsedMicro must not be less than 0",
                "creditsUsedMicro must be an integer number",
                "quantity must be an integer number",
            ]
        );
    }

    #[tokio::test]
    async fn the_bounds_precede_the_integer_rule_for_the_same_property() {
        let messages = messages(&body(
            "{\"creditsUsedMicro\":2000000000.5,\"quantity\":-2.5}",
        ))
        .await;

        assert_eq!(
            messages,
            vec![
                "creditsUsedMicro must not be greater than 1000000000",
                "creditsUsedMicro must be an integer number",
                "quantity must not be less than 1",
                "quantity must be an integer number",
            ]
        );
    }

    #[tokio::test]
    async fn an_out_of_range_value_reports_only_the_bound_it_broke() {
        let messages = messages(&body("{\"creditsUsedMicro\":-1,\"quantity\":20000}")).await;

        assert_eq!(
            messages,
            vec![
                "creditsUsedMicro must not be less than 0",
                "quantity must not be greater than 10000",
            ]
        );
    }

    #[tokio::test]
    async fn an_optional_key_accepts_null_and_rejects_the_wrong_shape() {
        assert!(validation_denial(&body(
            "{\"creditsUsedMicro\":0,\"quantity\":1,\"operation\":null,\"operationType\":null,\"resourceContext\":null,\"userWorkspaceId\":null}"
        ))
        .is_none());

        let messages = messages(&body(
            "{\"creditsUsedMicro\":0,\"quantity\":1,\"operation\":7,\"operationType\":\"SUBSCRIPTION\",\"resourceContext\":true,\"userWorkspaceId\":\"not-a-uuid\"}",
        ))
        .await;

        assert_eq!(
            messages,
            vec![
                "operation must be a string",
                "operationType must be one of the following values: AI_CHAT_TOKEN, AI_WORKFLOW_TOKEN, WORKFLOW_EXECUTION, CODE_EXECUTION, WEB_SEARCH, CALL_RECORDING, EMAIL_SEND, APP_OPERATION",
                "resourceContext must be a string",
                "userWorkspaceId must be a UUID",
            ]
        );
    }

    #[test]
    fn the_uuid_shape_rule_matches_the_reference_validator_pattern() {
        assert!(is_uuid_text(&serde_json::json!(
            "225e7928-1a2b-4c3d-8e9f-0123456789ab"
        )));
        assert!(is_uuid_text(&serde_json::json!(
            "225E7928-1A2B-4C3D-8E9F-0123456789AB"
        )));
        assert!(!is_uuid_text(&serde_json::json!(
            "225e79281a2b4c3d8e9f0123456789ab"
        )));
        assert!(!is_uuid_text(&serde_json::json!(
            "{225e7928-1a2b-4c3d-8e9f-0123456789ab}"
        )));
        assert!(!is_uuid_text(&serde_json::json!(
            "225e7928-1a2b-4c3d-8e9f-0123456789"
        )));
        assert!(!is_uuid_text(&serde_json::json!(42)));
    }

    #[test]
    fn a_charge_reads_its_validated_values_off_the_body() {
        let charge = charge_of(&body(
            "{\"creditsUsedMicro\":250,\"quantity\":3,\"operation\":\"greet\",\"resourceContext\":\"run-1\",\"userWorkspaceId\":\"225e7928-1a2b-4c3d-8e9f-0123456789ab\"}",
        ));

        assert_eq!(
            charge,
            Charge {
                credits_used_micro: 250,
                quantity: 3,
                operation: Some("greet".to_string()),
                operation_type: None,
                resource_context: Some("run-1".to_string()),
                user_workspace_id: Some("225e7928-1a2b-4c3d-8e9f-0123456789ab".to_string()),
            }
        );
    }

    #[test]
    fn the_billing_disabled_not_found_precedes_the_application_check() {
        let valid = body("{\"creditsUsedMicro\":0,\"quantity\":1}");
        let denial = match charge_admission(Guard::RequiresApplicationToken, &valid, false) {
            Admission::Denied(denial) => denial,
            Admission::Accepted(_, _) => panic!("billing disabled must refuse the charge"),
        };

        assert_eq!(denial.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn the_pipe_runs_before_the_billing_check_and_the_application_check() {
        let invalid = body("{\"creditsUsedMicro\":-5}");
        let denial = match charge_admission(Guard::RequiresApplicationToken, &invalid, true) {
            Admission::Denied(denial) => denial,
            Admission::Accepted(_, _) => panic!("an invalid body must be refused"),
        };

        assert_eq!(denial.status(), StatusCode::BAD_REQUEST);

        let valid = body("{\"creditsUsedMicro\":0,\"quantity\":1}");
        let denial = match charge_admission(Guard::RequiresApplicationToken, &valid, true) {
            Admission::Denied(denial) => denial,
            Admission::Accepted(_, _) => panic!("an unbound principal must be refused"),
        };

        assert_eq!(denial.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn the_access_policy_refusals_precede_the_pipe() {
        let invalid = body("{\"creditsUsedMicro\":-5}");
        let expected = [
            (Guard::Anonymous, r#"{"message":"Forbidden resource""#),
            (
                Guard::PrincipalRefused,
                r#"{"message":"This endpoint is not available to this caller""#,
            ),
        ];

        for (guard, prefix) in expected {
            let denial = match charge_admission(guard, &invalid, true) {
                Admission::Denied(denial) => denial,
                Admission::Accepted(_, _) => panic!("the guard stage must refuse"),
            };
            let text = String::from_utf8(
                axum::body::to_bytes(denial.into_body(), usize::MAX)
                    .await
                    .expect("read body")
                    .to_vec(),
            )
            .expect("utf8 body");

            assert!(text.starts_with(prefix), "{text}");
        }
    }

    #[test]
    fn an_application_principal_with_a_declared_body_reaches_the_debit() {
        let principal = Principal {
            workspace_id: Uuid::new_v4(),
            application_id: Uuid::new_v4(),
            user_workspace_id: None,
        };
        let admission = charge_admission(
            Guard::Application(principal.clone()),
            &body("{\"creditsUsedMicro\":12,\"quantity\":3,\"resourceContext\":\"run-9\"}"),
            true,
        );

        match admission {
            Admission::Accepted(admitted, charge) => {
                assert_eq!(admitted, principal);
                assert_eq!(charge.credits_used_micro, 12);
                assert_eq!(charge.quantity, 3);
                assert_eq!(charge.resource_context.as_deref(), Some("run-9"));
            }
            Admission::Denied(_) => panic!("the declared body must be accepted"),
        }
    }

    #[test]
    fn the_undecorated_operation_type_falls_back_to_app_operation() {
        let charge = Charge {
            credits_used_micro: 10,
            quantity: 1,
            operation: None,
            operation_type: None,
            resource_context: None,
            user_workspace_id: None,
        };

        assert_eq!(
            resolve_operation(&charge, None).expect("default operation"),
            DEFAULT_APP_USAGE_OPERATION_TYPE
        );

        let named = Charge {
            operation_type: Some("WEB_SEARCH".to_string()),
            ..charge.clone()
        };

        assert_eq!(
            resolve_operation(&named, None).expect("named operation"),
            "WEB_SEARCH"
        );
    }

    #[test]
    fn a_declared_operation_resolves_through_the_manifest_entry() {
        let charge = Charge {
            credits_used_micro: 10,
            quantity: 1,
            operation: Some("greet".to_string()),
            operation_type: None,
            resource_context: None,
            user_workspace_id: None,
        };
        let operations = serde_json::json!({
            "greet": { "label": "Greet" },
            "search": { "label": "Search", "operationType": "WEB_SEARCH" },
            "broken": { "operationType": "SUBSCRIPTION" },
            "typed": { "operationType": 7 },
            "absent": null
        });

        assert_eq!(
            resolve_operation(&charge, Some(&operations)).expect("declared default"),
            DEFAULT_APP_USAGE_OPERATION_TYPE
        );

        let declared = Charge {
            operation: Some("search".to_string()),
            ..charge.clone()
        };

        assert_eq!(
            resolve_operation(&declared, Some(&operations)).expect("declared"),
            "WEB_SEARCH"
        );

        for name in ["missing", "absent", "__proto__", "constructor"] {
            let undeclared = Charge {
                operation: Some(name.to_string()),
                ..charge.clone()
            };
            let denial = *match resolve_operation(&undeclared, Some(&operations)) {
                Ok(_) => panic!("{name} is not an own key of the manifest"),
                Err(denial) => denial,
            };

            assert_eq!(denial.status(), StatusCode::BAD_REQUEST);
        }

        for name in ["broken", "typed"] {
            let unknown = Charge {
                operation: Some(name.to_string()),
                ..charge.clone()
            };
            let denial = *match resolve_operation(&unknown, Some(&operations)) {
                Ok(_) => panic!("{name} declares a usable operationType"),
                Err(denial) => denial,
            };

            assert_eq!(denial.status(), StatusCode::BAD_REQUEST);
        }
    }

    #[test]
    fn the_operation_units_answer_the_reference_table() {
        assert_eq!(unit_for("AI_CHAT_TOKEN"), "TOKEN");
        assert_eq!(unit_for("AI_WORKFLOW_TOKEN"), "TOKEN");
        assert_eq!(unit_for("CALL_RECORDING"), "MINUTE");
        assert_eq!(unit_for("WORKFLOW_EXECUTION"), "INVOCATION");
        assert_eq!(unit_for("CODE_EXECUTION"), "INVOCATION");
        assert_eq!(unit_for("WEB_SEARCH"), "INVOCATION");
        assert_eq!(unit_for("EMAIL_SEND"), "INVOCATION");
        assert_eq!(unit_for("APP_OPERATION"), "INVOCATION");
    }

    #[test]
    fn a_debit_only_counts_when_the_limit_unit_matches_the_event_unit() {
        let charge = Charge {
            credits_used_micro: 500_000,
            quantity: 4,
            operation: None,
            operation_type: None,
            resource_context: None,
            user_workspace_id: None,
        };
        let counter = |unit: &str| AppCounter {
            key: "k".to_string(),
            unit: unit.to_string(),
            limit_value: 10,
            ttl_ms: 1000,
        };

        assert_eq!(
            debit_amount(&counter("INVOCATION"), "WEB_SEARCH", &charge),
            4
        );
        assert_eq!(debit_amount(&counter("TOKEN"), "AI_CHAT_TOKEN", &charge), 4);
        assert_eq!(debit_amount(&counter("TOKEN"), "WEB_SEARCH", &charge), 0);
        assert_eq!(
            debit_amount(&counter("MINUTE"), "CALL_RECORDING", &charge),
            4
        );
        assert_eq!(
            debit_amount(&counter("CREDIT"), "WEB_SEARCH", &charge),
            500_000
        );
        assert_eq!(
            debit_amount(&counter("USER_CREDIT"), "WEB_SEARCH", &charge),
            0
        );
        assert_eq!(debit_amount(&counter("REQUEST"), "WEB_SEARCH", &charge), 0);
    }

    #[tokio::test]
    async fn the_no_content_answer_carries_nobody() {
        let response = no_content();

        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .is_none());
        assert_eq!(
            axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("read body")
                .len(),
            0
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::app_billing::credits::read_consumed;
    use crate::app_billing::credits::SPENDER_TYPE_APPLICATION;
    use crate::app_billing::test_support::insert_app_limit;
    use crate::app_billing::test_support::insert_user_workspace;
    use crate::app_billing::test_support::seeded_billing;
    use crate::app_billing::test_support::seeded_principal;
    use crate::app_billing::test_support::set_billing_operations;
    use crate::app_billing::test_support::soft_delete_user_workspace;
    use crate::app_billing::test_support::test_database_url;
    use crate::app_billing::test_support::test_redis_url;
    use crate::app_billing::test_support::SeededBilling;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    async fn seeded() -> SeededBilling {
        let database_url = test_database_url().expect("the isolated workspace test database");
        let redis_url = test_redis_url().expect("the test redis");

        seeded_billing(&database_url, &redis_url)
            .await
            .expect("seeded billing workspace")
    }

    fn charge(operation: Option<&str>, user_workspace_id: Option<&str>) -> Charge {
        Charge {
            credits_used_micro: 1_000_000,
            quantity: 1,
            operation: operation.map(str::to_owned),
            operation_type: None,
            resource_context: None,
            user_workspace_id: user_workspace_id.map(str::to_owned),
        }
    }

    async fn denial_message(denial: Response) -> String {
        let bytes = axum::body::to_bytes(denial.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();
        let body: Value = serde_json::from_slice(&bytes).expect("json body");

        body["message"]
            .as_str()
            .expect("a string message")
            .to_owned()
    }

    #[tokio::test]
    async fn a_manifest_entry_on_the_application_row_resolves_the_operation() {
        if test_database_url().is_none() {
            return;
        }
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        set_billing_operations(
            &seeded,
            seeded.application_id,
            r#"{"operations":{"greet":{"operationType":"AI_CHAT_TOKEN"}}}"#,
        )
        .await;
        let operations = billable_operations(
            &seeded.state().core_pool,
            seeded.seeded.workspace_id,
            seeded.application_id,
        )
        .await
        .expect("the application row carries the declared manifest");

        assert_eq!(
            operations,
            serde_json::json!({"greet": {"operationType": "AI_CHAT_TOKEN"}})
        );
        assert_eq!(
            resolve_operation(&charge(Some("greet"), None), Some(&operations))
                .expect("the declared entry carries a known operationType"),
            "AI_CHAT_TOKEN"
        );

        let undeclared = resolve_operation(&charge(Some("untitled"), None), Some(&operations))
            .expect_err("the manifest declares no such operation");

        assert_eq!(undeclared.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            denial_message(*undeclared).await,
            "Application declares no billable operation named \"untitled\"."
        );
    }

    #[tokio::test]
    async fn attribution_reads_a_user_workspace_only_from_the_callers_workspace() {
        if test_database_url().is_none() {
            return;
        }
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let own = insert_user_workspace(&seeded, "attributed").await;
        let principal = seeded_principal(&seeded);
        let state = seeded.state();
        let text = own.to_string();

        assert_eq!(
            attributed_user_workspace_id(state, &principal, &charge(None, Some(&text))).await,
            Some(own),
            "a userWorkspace of the callers workspace is attributed"
        );

        let foreign = Principal {
            workspace_id: Uuid::new_v4(),
            application_id: principal.application_id,
            user_workspace_id: None,
        };

        assert_eq!(
            attributed_user_workspace_id(state, &foreign, &charge(None, Some(&text))).await,
            None,
            "the row exists but belongs to another workspace"
        );
        assert_eq!(
            attributed_user_workspace_id(state, &principal, &charge(None, Some("not-a-uuid")))
                .await,
            None,
            "an unparsable id never reaches the lookup"
        );
        assert_eq!(
            attributed_user_workspace_id(state, &principal, &charge(None, None)).await,
            None,
            "no key means no attribution"
        );
    }

    #[tokio::test]
    async fn a_principal_bound_to_a_user_workspace_wins_over_the_body_key() {
        if test_database_url().is_none() {
            return;
        }
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let bound = insert_user_workspace(&seeded, "bound").await;
        let body = insert_user_workspace(&seeded, "body").await;
        let principal = Principal {
            workspace_id: seeded.seeded.workspace_id,
            application_id: seeded.application_id,
            user_workspace_id: Some(bound),
        };

        assert_eq!(
            attributed_user_workspace_id(
                seeded.state(),
                &principal,
                &charge(None, Some(&body.to_string()))
            )
            .await,
            Some(bound),
            "the token binding is read before the body key"
        );
    }

    #[tokio::test]
    async fn a_soft_deleted_user_workspace_is_never_attributed() {
        if test_database_url().is_none() {
            return;
        }
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let own = insert_user_workspace(&seeded, "retired").await;
        let principal = seeded_principal(&seeded);
        let state = seeded.state();
        let text = own.to_string();

        assert_eq!(
            attributed_user_workspace_id(state, &principal, &charge(None, Some(&text))).await,
            Some(own),
            "the row attributes while it is live"
        );

        soft_delete_user_workspace(&seeded, own).await;

        let still_stored = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.\"userWorkspace\" WHERE id = $1 AND \"deletedAt\" IS NOT NULL",
        )
        .bind(own)
        .fetch_one(&state.core_pool)
        .await
        .expect("count the retired row");

        assert_eq!(still_stored, 1, "the row is soft-deleted, not removed");
        assert_eq!(
            attributed_user_workspace_id(state, &principal, &charge(None, Some(&text))).await,
            None,
            "typeorm adds deletedAt IS NULL to every select of a @DeleteDateColumn entity, so the reference excludes it"
        );
    }

    #[tokio::test]
    async fn a_charge_moves_only_the_redis_counters_the_quota_service_owns() {
        if test_database_url().is_none() {
            return;
        }
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        let state = seeded.state();
        set_billing_operations(
            &seeded,
            seeded.application_id,
            r#"{"operations":{"greet":{"operationType":"APP_OPERATION"}}}"#,
        )
        .await;
        insert_app_limit(
            &seeded,
            "APP_OPERATION",
            SPENDER_TYPE_APPLICATION,
            &seeded.application_id.to_string(),
            "INVOCATION",
            "day",
            10,
        )
        .await;
        let counters = counters_for(
            principal.workspace_id,
            &matching_limits(
                &app_limits(&state.core_pool, principal.workspace_id).await,
                &usage_spenders(&principal, None),
                "APP_OPERATION",
            ),
            Utc::now(),
        );

        assert_eq!(counters.len(), 1);

        let usage_relations = sqlx::query_scalar::<_, String>(
            "SELECT tablename FROM pg_tables WHERE schemaname = 'core' AND tablename ILIKE '%usage%' ORDER BY tablename",
        )
        .fetch_all(&state.core_pool)
        .await
        .expect("list the usage relations");

        assert_eq!(
            usage_relations,
            vec!["usageLimit".to_string()],
            "the port has no usage-event or usage-consumption table to write a charge into"
        );

        let limits_before = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.\"usageLimit\" WHERE \"workspaceId\" = $1",
        )
        .bind(principal.workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("count the limit rows");

        let debits: Vec<(AppCounter, i64)> = counters
            .iter()
            .map(|counter| (counter.clone(), 1_000_000))
            .collect();

        debit_counters(state, &debits).await;

        let limits_after = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.\"usageLimit\" WHERE \"workspaceId\" = $1",
        )
        .bind(principal.workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("count the limit rows again");

        assert_eq!(limits_before, limits_after);
        assert_eq!(
            read_consumed(state, &counters).await,
            vec![Some(1_000_000)],
            "the debit lands on the counter and nowhere else"
        );
    }
}
