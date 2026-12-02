#![allow(dead_code)]

use serde_json::{json, Value};

use crate::metadata::api::errors::GraphQlError;

pub const AI_CHAT_ASSISTANT_NAME: &str = "Ada";
pub const QUOTA_EXHAUSTED: &str = "QUOTA_EXHAUSTED";
pub const PERMISSION_DENIED: &str = "PERMISSION_DENIED";

pub const THREAD_NOT_FOUND: &str = "THREAD_NOT_FOUND";
pub const CHAT_CHANNEL_NOT_FOUND: &str = "CHAT_CHANNEL_NOT_FOUND";
pub const MESSAGE_NOT_FOUND: &str = "MESSAGE_NOT_FOUND";
pub const AGENT_NOT_FOUND: &str = "AGENT_NOT_FOUND";
pub const TOOL_CALL_NOT_FOUND: &str = "TOOL_CALL_NOT_FOUND";
pub const RUN_AS_WORKSPACE_MEMBER_NOT_FOUND: &str = "RUN_AS_WORKSPACE_MEMBER_NOT_FOUND";
pub const INVALID_AGENT_INPUT: &str = "INVALID_AGENT_INPUT";
pub const TOOL_CALL_NOT_PENDING: &str = "TOOL_CALL_NOT_PENDING";
pub const INVALID_TOOL_CALL_OUTPUT: &str = "INVALID_TOOL_CALL_OUTPUT";
pub const CONTEXT_WINDOW_EXCEEDED: &str = "CONTEXT_WINDOW_EXCEEDED";
pub const CHAT_THREAD_CANNOT_LEAVE_CHANNEL: &str = "CHAT_THREAD_CANNOT_LEAVE_CHANNEL";
pub const CHAT_RECIPIENTS_CANNOT_REPLY: &str = "CHAT_RECIPIENTS_CANNOT_REPLY";
pub const NO_FAILED_TURN_TO_RETRY: &str = "NO_FAILED_TURN_TO_RETRY";
pub const CHAT_UPGRADE_IN_PROGRESS: &str = "CHAT_UPGRADE_IN_PROGRESS";
pub const THREAD_AWAITING_ANSWER: &str = "THREAD_AWAITING_ANSWER";
pub const AGENT_IS_INACTIVE: &str = "AGENT_IS_INACTIVE";
pub const RUN_AGENT_NOT_ALLOWED: &str = "RUN_AGENT_NOT_ALLOWED";
pub const RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED: &str = "RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED";
pub const TOOL_CALL_RESOLUTION_FORBIDDEN: &str = "TOOL_CALL_RESOLUTION_FORBIDDEN";
pub const MODEL_NOT_ALLOWED_BY_DATA_POLICY: &str = "MODEL_NOT_ALLOWED_BY_DATA_POLICY";
pub const AGENT_EXECUTION_FAILED: &str = "AGENT_EXECUTION_FAILED";
pub const API_KEY_NOT_CONFIGURED: &str = "API_KEY_NOT_CONFIGURED";
pub const STREAM_INTERRUPTED: &str = "STREAM_INTERRUPTED";

pub const THREAD_NOT_FOUND_MESSAGE: &str = "Thread not found";
pub const CHAT_CHANNEL_NOT_FOUND_MESSAGE: &str = "Chat channel not found";
pub const CHAT_UPGRADE_IN_PROGRESS_MESSAGE: &str =
    "Chats are not available until this workspace finishes upgrading";
pub const NO_FAILED_TURN_TO_RETRY_MESSAGE: &str = "There is no failed turn to retry on this thread";
pub const THREAD_AWAITING_ANSWER_MESSAGE: &str =
    "The conversation is waiting on an answer; answer it before sending a message";
pub const API_KEY_NOT_CONFIGURED_MESSAGE: &str =
    "No AI models are available. Configure at least one AI provider.";
pub const TOOL_CALL_NOT_FOUND_MESSAGE: &str = "The tool call to answer could not be found";
pub const TOOL_CALL_NOT_PENDING_MESSAGE: &str = "This tool call is no longer waiting for an answer";
pub const TOOL_CALL_BUSY_MESSAGE: &str = "The conversation is busy with another answer or response";
pub const TOOL_CALL_BUSY_FRIENDLY: &str = "This conversation is busy. Try again.";
pub const TOOL_CALL_NOT_READY_MESSAGE: &str =
    "The run waiting on this call is not ready for an answer yet";
pub const TOOL_CALL_NOT_READY_FRIENDLY: &str =
    "This request is still getting ready. Try again in a moment.";
pub const CHAT_RECIPIENTS_CANNOT_REPLY_MESSAGE: &str =
    "None of the requested recipients can reply in this chat";
pub const CHAT_THREAD_CANNOT_LEAVE_CHANNEL_MESSAGE: &str =
    "A chat without an owner cannot leave its channel";
pub const DIRECT_MESSAGE_PAIR_REQUIRED_MESSAGE: &str =
    "Direct messages require two valid workspace member IDs";
pub const DIRECT_MESSAGE_PAIR_DISTINCT_MESSAGE: &str =
    "Direct messages require two different workspace members";
pub const DIRECT_MESSAGE_NO_FILES_MESSAGE: &str =
    "Direct messages do not support files or channels";
pub const RUN_AGENT_ONE_SOURCE_MESSAGE: &str = "Provide exactly one of input, prompt or messages";
pub const RUN_AGENT_EMPTY_PROMPT_MESSAGE: &str = "prompt must not be empty";
pub const RUN_AGENT_EMPTY_MESSAGES_MESSAGE: &str = "messages must not be empty";
pub const RUN_AGENT_EMPTY_INPUT_MESSAGE: &str =
    "input must hold messages with content or attachments";
pub const RUN_AGENT_THREAD_KEY_MESSAGE: &str = "thread.key must not be empty";
pub const RUN_AGENT_CONVERSATION_ROLE_MESSAGE: &str =
    "A conversation already holds its replies, so only user messages can be sent to it";
pub const RUN_AGENT_NO_OUTPUT_FIELDS_MESSAGE: &str =
    "This agent has no output fields. Add at least one output field to its response format.";
pub const RUN_AGENT_NEEDS_DEFAULT_ROLE_MESSAGE: &str =
    "ai.generate needs a default role on the application; declare one with defineApplicationRole()";
pub const GENERATION_RUN_WITHOUT_RESULT_MESSAGE: &str =
    "A run without a conversation ended {status} without a result";
pub const GENERATION_COMPLETED_WITHOUT_TEXT_MESSAGE: &str = "A completed text run returned no text";
pub const MODEL_DISABLED_MESSAGE: &str =
    "The selected model has been disabled by the administrator.";
pub const MODEL_DISABLED_FRIENDLY: &str = "This model is no longer available. Pick another one.";
pub const TOOL_CALL_TURN_NOT_FOUND_MESSAGE: &str = "Tool call turn not found";
pub const TOOL_CALL_CONTEXT_REQUIRED_MESSAGE: &str =
    "Resolving this tool call requires the original application context";
pub const CHAT_UPGRADE_IN_PROGRESS_DIRECT_MESSAGE_MESSAGE: &str =
    "Direct messages are unavailable until this workspace finishes upgrading";
pub const ANSWER_REQUIRES_SIGNED_IN_MESSAGE: &str = "Answering requires a signed-in person";
pub const ANSWER_REQUIRES_ROLE_MESSAGE: &str = "Answering requires a role in the workspace";
pub const RUN_ALREADY_EXISTS_MESSAGE: &str = "Run {runId} already exists; pass a new runId";
pub const MODEL_NOT_IN_REGISTRY_MESSAGE: &str =
    "Model {modelId} not found in registry. Check that the corresponding AI provider is configured.";

pub const PERMISSION_DENIED_MESSAGE: &str =
    "Entity performing the request does not have permission";
pub const PERMISSION_DENIED_FRIENDLY: &str = "User does not have permission.";

pub const ANSWER_INPUT_TYPE: &str = "AnswerToolCallInput";
pub const ANSWER_INPUT_TYPE_LABEL: &str = "AnswerToolCallInput!";
pub const ANSWER_INPUT_REJECTED_FRIENDLY: &str = "An error occurred.";
pub const ANSWER_UUID_SCALAR_MESSAGE: &str = "UUID must be a string";
pub const ANSWER_THREAD_ID_UUID_MESSAGE: &str = "threadId must be a UUID";
pub const ANSWER_TOOL_CALL_ID_EMPTY_MESSAGE: &str = "toolCallId should not be empty";
pub const ANSWER_RESPONSE_OBJECT_MESSAGE: &str = "response must be an object";
pub const ANSWER_FIELD_LABEL: &str = "Mutation.answerToolCall";

pub fn answer_requires_permission_message(setting: &str) -> String {
    format!("Answering this request requires the {setting} permission")
}

fn build(
    message: impl Into<String>,
    graphql_code: &'static str,
    ai_code: &'static str,
    friendly: &str,
) -> GraphQlError {
    GraphQlError::new(message, graphql_code)
        .with_sub_code(ai_code)
        .with_user_friendly_message(friendly)
}

pub fn permission_flag_denied() -> GraphQlError {
    build(
        PERMISSION_DENIED_MESSAGE,
        crate::metadata::api::errors::FORBIDDEN,
        PERMISSION_DENIED,
        PERMISSION_DENIED_FRIENDLY,
    )
}

pub fn thread_not_found() -> GraphQlError {
    build(
        THREAD_NOT_FOUND_MESSAGE,
        crate::metadata::api::errors::NOT_FOUND,
        THREAD_NOT_FOUND,
        "Chat thread not found.",
    )
}

pub fn chat_channel_not_found() -> GraphQlError {
    build(
        CHAT_CHANNEL_NOT_FOUND_MESSAGE,
        crate::metadata::api::errors::NOT_FOUND,
        CHAT_CHANNEL_NOT_FOUND,
        "Channel not found.",
    )
}

pub fn message_not_found(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::NOT_FOUND,
        MESSAGE_NOT_FOUND,
        "Chat message not found.",
    )
}

pub fn agent_not_found(agent_universal_identifier: &str) -> GraphQlError {
    build(
        format!("Agent {agent_universal_identifier} not found"),
        crate::metadata::api::errors::NOT_FOUND,
        AGENT_NOT_FOUND,
        "Agent not found.",
    )
}

pub fn run_as_workspace_member_not_found(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::NOT_FOUND,
        RUN_AS_WORKSPACE_MEMBER_NOT_FOUND,
        "Workspace member not found.",
    )
}

pub fn tool_call_not_found() -> GraphQlError {
    build(
        TOOL_CALL_NOT_FOUND_MESSAGE,
        crate::metadata::api::errors::NOT_FOUND,
        TOOL_CALL_NOT_FOUND,
        "This request for input could not be found.",
    )
}

pub fn invalid_agent_input(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::BAD_USER_INPUT,
        INVALID_AGENT_INPUT,
        "Invalid agent input.",
    )
}

pub fn invalid_tool_call_output(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::BAD_USER_INPUT,
        INVALID_TOOL_CALL_OUTPUT,
        "Invalid answer for this request.",
    )
}

pub fn input_rejected(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_user_friendly_message(ANSWER_INPUT_REJECTED_FRIENDLY)
}

pub fn tool_call_not_pending(message: &str, friendly: &str) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::BAD_USER_INPUT,
        TOOL_CALL_NOT_PENDING,
        friendly,
    )
}

pub fn context_window_exceeded(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::BAD_USER_INPUT,
        CONTEXT_WINDOW_EXCEEDED,
        "This conversation is too long for the model. Start a new thread to continue.",
    )
}

pub fn chat_recipients_cannot_reply() -> GraphQlError {
    build(
        CHAT_RECIPIENTS_CANNOT_REPLY_MESSAGE,
        crate::metadata::api::errors::BAD_USER_INPUT,
        CHAT_RECIPIENTS_CANNOT_REPLY,
        &format!(
            "None of the people you picked can reply in this chat. Add {AI_CHAT_ASSISTANT_NAME} or someone who can reply."
        ),
    )
}

pub fn chat_thread_cannot_leave_channel() -> GraphQlError {
    build(
        CHAT_THREAD_CANNOT_LEAVE_CHANNEL_MESSAGE,
        crate::metadata::api::errors::BAD_USER_INPUT,
        CHAT_THREAD_CANNOT_LEAVE_CHANNEL,
        "This chat has no owner, so it has to stay in a channel.",
    )
}

pub fn no_failed_turn_to_retry() -> GraphQlError {
    build(
        NO_FAILED_TURN_TO_RETRY_MESSAGE,
        crate::metadata::api::errors::CONFLICT,
        NO_FAILED_TURN_TO_RETRY,
        "There is no failed message to retry.",
    )
}

pub fn chat_upgrade_in_progress() -> GraphQlError {
    build(
        CHAT_UPGRADE_IN_PROGRESS_MESSAGE,
        crate::metadata::api::errors::CONFLICT,
        CHAT_UPGRADE_IN_PROGRESS,
        "Chats are not available yet. Try again in a few minutes.",
    )
}

pub fn direct_message_upgrade_in_progress() -> GraphQlError {
    build(
        CHAT_UPGRADE_IN_PROGRESS_DIRECT_MESSAGE_MESSAGE,
        crate::metadata::api::errors::CONFLICT,
        CHAT_UPGRADE_IN_PROGRESS,
        "Chats are not available yet. Try again in a few minutes.",
    )
}

pub fn thread_awaiting_answer() -> GraphQlError {
    build(
        THREAD_AWAITING_ANSWER_MESSAGE,
        crate::metadata::api::errors::CONFLICT,
        THREAD_AWAITING_ANSWER,
        "This conversation is waiting on an earlier request. Send your message once it is answered or done.",
    )
}

pub fn agent_is_inactive(agent_universal_identifier: &str) -> GraphQlError {
    build(
        format!("Agent {agent_universal_identifier} is archived"),
        crate::metadata::api::errors::FORBIDDEN,
        AGENT_IS_INACTIVE,
        "This agent is archived.",
    )
}

pub fn run_agent_not_allowed(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::FORBIDDEN,
        RUN_AGENT_NOT_ALLOWED,
        "This action is not available for your request.",
    )
}

pub fn run_as_workspace_member_not_allowed(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::FORBIDDEN,
        RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED,
        "This action is not available for your request.",
    )
}

pub fn tool_call_resolution_forbidden(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::FORBIDDEN,
        TOOL_CALL_RESOLUTION_FORBIDDEN,
        "You are not allowed to answer this request.",
    )
}

pub fn model_not_allowed_by_data_policy(model_id: &str) -> GraphQlError {
    build(
        format!("Model {model_id} does not meet the workspace data policy"),
        crate::metadata::api::errors::FORBIDDEN,
        MODEL_NOT_ALLOWED_BY_DATA_POLICY,
        "The selected model is not allowed by this workspace's privacy settings.",
    )
}

pub fn no_model_meets_data_policy() -> GraphQlError {
    build(
        "No AI model meets the workspace data policy.",
        crate::metadata::api::errors::FORBIDDEN,
        MODEL_NOT_ALLOWED_BY_DATA_POLICY,
        "No AI model meets this workspace's privacy settings.",
    )
}

pub fn api_key_not_configured() -> GraphQlError {
    build(
        API_KEY_NOT_CONFIGURED_MESSAGE,
        crate::metadata::api::errors::INTERNAL_SERVER_ERROR,
        API_KEY_NOT_CONFIGURED,
        "API key is not configured.",
    )
}

pub fn agent_execution_failed(message: impl Into<String>, friendly: Option<&str>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::INTERNAL_SERVER_ERROR,
        AGENT_EXECUTION_FAILED,
        friendly.unwrap_or("Agent execution failed."),
    )
}

pub fn model_disabled() -> GraphQlError {
    agent_execution_failed(MODEL_DISABLED_MESSAGE, Some(MODEL_DISABLED_FRIENDLY))
}

pub fn unknown_model(model_id: &str) -> GraphQlError {
    build(
        format!("Model {model_id} not found in registry. Check that the corresponding AI provider is configured."),
        crate::metadata::api::errors::INTERNAL_SERVER_ERROR,
        API_KEY_NOT_CONFIGURED,
        "API key is not configured.",
    )
}

pub fn answer_requires_signed_in() -> GraphQlError {
    tool_call_resolution_forbidden(ANSWER_REQUIRES_SIGNED_IN_MESSAGE)
}

pub fn answer_requires_role() -> GraphQlError {
    tool_call_resolution_forbidden(ANSWER_REQUIRES_ROLE_MESSAGE)
}

pub fn answer_requires_permission(setting: &str) -> GraphQlError {
    tool_call_resolution_forbidden(answer_requires_permission_message(setting))
}

pub fn stream_interrupted(message: impl Into<String>) -> GraphQlError {
    build(
        message,
        crate::metadata::api::errors::INTERNAL_SERVER_ERROR,
        STREAM_INTERRUPTED,
        "The response was interrupted before it could finish.",
    )
}

pub fn quota_exhausted(message: impl Into<String>, friendly: &str) -> GraphQlError {
    build(message, QUOTA_EXHAUSTED, QUOTA_EXHAUSTED, friendly)
}

pub fn workspace_credits_exhausted() -> GraphQlError {
    quota_exhausted(
        "Credit allowance exhausted for this billing period",
        "Credit allowance exhausted for this billing period.",
    )
}

pub fn user_credits_exhausted() -> GraphQlError {
    quota_exhausted(
        "User credits allowance exhausted for this period",
        "Your AI credits for this period are used up.",
    )
}

pub fn merge_extensions(mut error: GraphQlError, extra: Value) -> GraphQlError {
    if !error.extensions.is_object() {
        error.extensions = json!({});
    }

    if let (Some(target), Some(source)) = (error.extensions.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }

    error
}

pub fn ai_code(error: &GraphQlError) -> Option<&str> {
    error.extensions.get("subCode").and_then(Value::as_str)
}

pub fn extension_keys(error: &GraphQlError) -> Vec<String> {
    let mut value = serde_json::to_value(error).unwrap_or(Value::Null);
    let mut keys: Vec<String> = value
        .get_mut("extensions")
        .and_then(Value::as_object_mut)
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();

    keys.sort();
    keys
}

pub fn is_thread_not_found(error: &GraphQlError) -> bool {
    error.code == crate::metadata::api::errors::NOT_FOUND
        && error.extensions.get("subCode").and_then(Value::as_str) == Some(THREAD_NOT_FOUND)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(error: GraphQlError) -> Value {
        serde_json::to_value(error).expect("serializable")
    }

    #[test]
    fn thread_not_found_collapses_denial_into_not_found() {
        let value = payload(thread_not_found());
        assert_eq!(value["message"], "Thread not found");
        assert_eq!(value["extensions"]["code"], "NOT_FOUND");
        assert_eq!(value["extensions"]["subCode"], "THREAD_NOT_FOUND");
        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            "Chat thread not found."
        );
    }

    #[test]
    fn the_guard_denial_carries_the_measured_forbidden_envelope() {
        let error = permission_flag_denied();
        let value = payload(error.clone());
        assert_eq!(value["message"], PERMISSION_DENIED_MESSAGE);
        assert_eq!(value["extensions"]["code"], "FORBIDDEN");
        assert_eq!(value["extensions"]["subCode"], PERMISSION_DENIED);
        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            PERMISSION_DENIED_FRIENDLY
        );
        assert_eq!(
            extension_keys(&error).join(","),
            "code,subCode,userFriendlyMessage"
        );
        assert_ne!(
            value["extensions"]["userFriendlyMessage"]
                .as_str()
                .unwrap_or_default(),
            "You do not have permission to access this feature. Please contact your workspace administrator for access."
        );
    }

    #[test]
    fn every_reachable_code_maps_to_the_reference_category() {
        let cases: Vec<(GraphQlError, &str, &str)> = vec![
            (thread_not_found(), "NOT_FOUND", THREAD_NOT_FOUND),
            (permission_flag_denied(), "FORBIDDEN", PERMISSION_DENIED),
            (
                chat_channel_not_found(),
                "NOT_FOUND",
                CHAT_CHANNEL_NOT_FOUND,
            ),
            (
                message_not_found("Message not found"),
                "NOT_FOUND",
                MESSAGE_NOT_FOUND,
            ),
            (agent_not_found("a"), "NOT_FOUND", AGENT_NOT_FOUND),
            (tool_call_not_found(), "NOT_FOUND", TOOL_CALL_NOT_FOUND),
            (
                run_as_workspace_member_not_found("x"),
                "NOT_FOUND",
                RUN_AS_WORKSPACE_MEMBER_NOT_FOUND,
            ),
            (
                invalid_agent_input("x"),
                "BAD_USER_INPUT",
                INVALID_AGENT_INPUT,
            ),
            (
                invalid_tool_call_output("x"),
                "BAD_USER_INPUT",
                INVALID_TOOL_CALL_OUTPUT,
            ),
            (
                tool_call_not_pending(TOOL_CALL_NOT_PENDING_MESSAGE, TOOL_CALL_NOT_PENDING_MESSAGE),
                "BAD_USER_INPUT",
                TOOL_CALL_NOT_PENDING,
            ),
            (
                context_window_exceeded("x"),
                "BAD_USER_INPUT",
                CONTEXT_WINDOW_EXCEEDED,
            ),
            (
                chat_recipients_cannot_reply(),
                "BAD_USER_INPUT",
                CHAT_RECIPIENTS_CANNOT_REPLY,
            ),
            (
                chat_thread_cannot_leave_channel(),
                "BAD_USER_INPUT",
                CHAT_THREAD_CANNOT_LEAVE_CHANNEL,
            ),
            (
                no_failed_turn_to_retry(),
                "CONFLICT",
                NO_FAILED_TURN_TO_RETRY,
            ),
            (
                chat_upgrade_in_progress(),
                "CONFLICT",
                CHAT_UPGRADE_IN_PROGRESS,
            ),
            (thread_awaiting_answer(), "CONFLICT", THREAD_AWAITING_ANSWER),
            (agent_is_inactive("a"), "FORBIDDEN", AGENT_IS_INACTIVE),
            (
                run_agent_not_allowed("x"),
                "FORBIDDEN",
                RUN_AGENT_NOT_ALLOWED,
            ),
            (
                run_as_workspace_member_not_allowed("x"),
                "FORBIDDEN",
                RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED,
            ),
            (
                tool_call_resolution_forbidden("x"),
                "FORBIDDEN",
                TOOL_CALL_RESOLUTION_FORBIDDEN,
            ),
            (
                model_not_allowed_by_data_policy("m"),
                "FORBIDDEN",
                MODEL_NOT_ALLOWED_BY_DATA_POLICY,
            ),
            (
                api_key_not_configured(),
                "INTERNAL_SERVER_ERROR",
                API_KEY_NOT_CONFIGURED,
            ),
            (
                agent_execution_failed("x", None),
                "INTERNAL_SERVER_ERROR",
                AGENT_EXECUTION_FAILED,
            ),
            (
                stream_interrupted("x"),
                "INTERNAL_SERVER_ERROR",
                STREAM_INTERRUPTED,
            ),
            (
                workspace_credits_exhausted(),
                QUOTA_EXHAUSTED,
                QUOTA_EXHAUSTED,
            ),
            (user_credits_exhausted(), QUOTA_EXHAUSTED, QUOTA_EXHAUSTED),
        ];

        assert_eq!(cases.len(), 26, "the reachable code set is pinned");

        for (error, expected_code, expected_sub_code) in cases {
            let value = payload(error);
            assert_eq!(
                value["extensions"]["code"], expected_code,
                "category for {expected_sub_code}"
            );
            assert_eq!(value["extensions"]["subCode"], expected_sub_code);
            assert!(
                value["extensions"]["userFriendlyMessage"].is_string(),
                "friendly message for {expected_sub_code}"
            );
        }
    }

    #[test]
    fn recipients_cannot_reply_names_the_assistant() {
        let value = payload(chat_recipients_cannot_reply());
        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            "None of the people you picked can reply in this chat. Add Ada or someone who can reply."
        );
    }

    #[test]
    fn the_data_policy_message_carries_the_model_id() {
        let value = payload(model_not_allowed_by_data_policy("gpt-4o"));
        assert_eq!(
            value["message"],
            "Model gpt-4o does not meet the workspace data policy"
        );
    }

    #[test]
    fn the_extensions_hold_exactly_the_reference_keys() {
        assert_eq!(
            extension_keys(&thread_not_found()),
            vec!["code", "subCode", "userFriendlyMessage"]
        );
        assert_eq!(
            extension_keys(&workspace_credits_exhausted()),
            vec!["code", "subCode", "userFriendlyMessage"]
        );
    }

    #[test]
    fn the_busy_and_not_ready_answers_keep_their_own_friendly_wording() {
        let busy = serde_json::to_value(tool_call_not_pending(
            TOOL_CALL_BUSY_MESSAGE,
            TOOL_CALL_BUSY_FRIENDLY,
        ))
        .expect("serializable");

        assert_eq!(busy["message"], TOOL_CALL_BUSY_MESSAGE);
        assert_eq!(busy["extensions"]["subCode"], TOOL_CALL_NOT_PENDING);
        assert_eq!(busy["extensions"]["code"], "BAD_USER_INPUT");
        assert_eq!(
            busy["extensions"]["userFriendlyMessage"],
            TOOL_CALL_BUSY_FRIENDLY
        );

        let not_ready = serde_json::to_value(tool_call_not_pending(
            TOOL_CALL_NOT_READY_MESSAGE,
            TOOL_CALL_NOT_READY_FRIENDLY,
        ))
        .expect("serializable");

        assert_eq!(not_ready["message"], TOOL_CALL_NOT_READY_MESSAGE);
        assert_eq!(not_ready["extensions"]["subCode"], TOOL_CALL_NOT_PENDING);
        assert_eq!(
            not_ready["extensions"]["userFriendlyMessage"],
            TOOL_CALL_NOT_READY_FRIENDLY
        );
    }

    #[test]
    fn the_two_data_policy_refusals_differ_in_message_and_friendly_text() {
        let requested = serde_json::to_value(model_not_allowed_by_data_policy("gpt-4o")).unwrap();
        let default_selection = serde_json::to_value(no_model_meets_data_policy()).unwrap();

        assert_eq!(requested["extensions"]["code"], "FORBIDDEN");
        assert_eq!(default_selection["extensions"]["code"], "FORBIDDEN");
        assert_eq!(
            requested["extensions"]["userFriendlyMessage"],
            "The selected model is not allowed by this workspace's privacy settings."
        );
        assert_eq!(
            default_selection["extensions"]["userFriendlyMessage"],
            "No AI model meets this workspace's privacy settings."
        );
    }

    #[test]
    fn both_upgrade_gates_share_the_conflict_code() {
        let chats = serde_json::to_value(chat_upgrade_in_progress()).unwrap();
        let direct = serde_json::to_value(direct_message_upgrade_in_progress()).unwrap();

        assert_eq!(chats["extensions"]["code"], "CONFLICT");
        assert_eq!(direct["extensions"]["code"], "CONFLICT");
        assert_eq!(
            chats["message"],
            "Chats are not available until this workspace finishes upgrading"
        );
        assert_eq!(
            direct["message"],
            "Direct messages are unavailable until this workspace finishes upgrading"
        );
    }

    #[test]
    fn an_unregistered_model_is_an_unconfigured_provider_not_an_execution_failure() {
        let value = serde_json::to_value(unknown_model("claude-sonnet-4")).unwrap();

        assert_eq!(value["extensions"]["code"], "INTERNAL_SERVER_ERROR");
        assert_eq!(value["extensions"]["subCode"], API_KEY_NOT_CONFIGURED);
        assert_eq!(
            value["message"],
            "Model claude-sonnet-4 not found in registry. Check that the corresponding AI provider is configured."
        );
    }

    #[test]
    fn the_credit_admission_gate_uses_the_usage_limit_category() {
        let workspace = serde_json::to_value(workspace_credits_exhausted()).unwrap();
        let user = serde_json::to_value(user_credits_exhausted()).unwrap();

        assert_eq!(workspace["extensions"]["code"], "QUOTA_EXHAUSTED");
        assert_eq!(workspace["extensions"]["subCode"], "QUOTA_EXHAUSTED");
        assert_eq!(
            workspace["message"],
            "Credit allowance exhausted for this billing period"
        );
        assert_eq!(
            user["extensions"]["userFriendlyMessage"],
            "Your AI credits for this period are used up."
        );
    }

    #[test]
    fn the_answer_tool_call_guard_keeps_the_named_permission() {
        let value = serde_json::to_value(answer_requires_permission("AI")).unwrap();

        assert_eq!(
            value["message"],
            "Answering this request requires the AI permission"
        );
        assert_eq!(
            value["extensions"]["subCode"],
            TOOL_CALL_RESOLUTION_FORBIDDEN
        );
        assert_eq!(value["extensions"]["code"], "FORBIDDEN");
    }

    #[test]
    fn the_predicate_recognises_only_the_opaque_denial() {
        assert!(is_thread_not_found(&thread_not_found()));
        assert!(!is_thread_not_found(&chat_channel_not_found()));
        assert!(!is_thread_not_found(&GraphQlError::not_found(
            "Thread not found"
        )));
        assert_eq!(ai_code(&tool_call_not_found()), Some(TOOL_CALL_NOT_FOUND));
    }
}
