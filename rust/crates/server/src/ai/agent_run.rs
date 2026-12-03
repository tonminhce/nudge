use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::{GraphQlError, NOT_FOUND};
use crate::metadata::api::service::OperationContext;
use crate::state::AppState;

use super::{access, chat, errors, llm, step_loop, stream, turns};

pub const RUN_THREAD_ID_NAMESPACE: Uuid =
    Uuid::from_u128(0xefa2_81f3_a348_4fde_9485_814f_b5d7_175a);
pub const RUN_CHANNEL_ID_NAMESPACE: Uuid =
    Uuid::from_u128(0x202c_7b8e_183c_4693_9c43_550f_b7da_4e34);
pub const APPLICATION_ONLY_CALLER: &str = "application";
pub const WORKSPACE_MEMBER_OWNER_PREFIX: &str = "workspaceMember";
pub const STOP_REQUEST_KEY_PREFIX: &str = "agent-run-stop-request";
pub const STOP_CHANNEL_PREFIX: &str = "agent-run-stop";
pub const STOP_MESSAGE: &str = "stop";
pub const STOP_REQUEST_MARKER: &str = "1";
pub const STOP_POLL_INTERVAL_MS: u64 = 250;
pub const RUN_STATUS_COMPLETED: &str = "COMPLETED";
pub const RUN_STATUS_SUSPENDED: &str = "SUSPENDED";
pub const RUN_STATUS_FAILED: &str = "FAILED";
pub const RUN_STATUS_RUNNING: &str = "RUNNING";
#[cfg(test)]
pub const RUN_STATUSES: [&str; 4] = [
    RUN_STATUS_COMPLETED,
    RUN_STATUS_SUSPENDED,
    RUN_STATUS_FAILED,
    RUN_STATUS_RUNNING,
];
#[cfg(test)]
pub const RUN_AGENT_RESULT_KEYS: [&str; 7] = [
    "__typename",
    "threadId",
    "runId",
    "status",
    "result",
    "error",
    "success",
];
#[cfg(test)]
pub const GENERATE_RESULT_KEYS: [&str; 7] = [
    "__typename",
    "success",
    "text",
    "object",
    "error",
    "runId",
    "usage",
];
pub const RUN_AGENT_MESSAGE_SOURCES: [&str; 3] = ["input", "prompt", "messages"];
#[cfg(test)]
pub const AI_GENERATE_USAGE_KEYS: [&str; 3] = ["__typename", "inputTokens", "outputTokens"];
pub const STREAM_ENDED_EVENT: &str = "stream-ended";

fn internal(error: impl std::fmt::Display) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

pub struct Caller<'a> {
    pub state: &'a AppState,
    pub pool: &'a PgPool,
    pub redis: &'a redis::Client,
    pub schema: String,
    pub workspace_id: Uuid,
    pub member_id: Option<Uuid>,
    pub user_workspace_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
    pub auth: &'a AuthContext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStreamOwner {
    Application {
        application_id: Uuid,
        workspace_member_id: Option<Uuid>,
    },
    WorkspaceMember {
        workspace_member_id: Uuid,
    },
}

pub struct AgentRow {
    pub id: Uuid,
    pub label: String,
    pub is_active: bool,
    pub application_id: Option<Uuid>,
    pub model_id: Option<String>,
    pub response_format: Option<Value>,
}

pub struct RunSpec<'a> {
    pub model_id: &'a str,
    pub run_id: Uuid,
    pub thread_id: Option<Uuid>,
    pub agent_id: Option<Uuid>,
    pub prompt_cache_key: String,
    pub context_messages: Vec<llm::ChatMessage>,
    pub messages: Vec<llm::ChatMessage>,
    pub is_aborted: Arc<AtomicBool>,
}

fn caller<'a>(ctx: &'a OperationContext<'a>) -> Result<Caller<'a>, GraphQlError> {
    let auth = ctx.auth.ok_or_else(errors::permission_flag_denied)?;

    Ok(Caller {
        state: ctx.state,
        pool: &ctx.state.core_pool,
        redis: &ctx.state.redis,
        schema: nudge_core::ids::workspace_schema_name(&ctx.workspace_id),
        workspace_id: ctx.workspace_id,
        member_id: auth.workspace_member_id,
        user_workspace_id: auth.user_workspace_id,
        application_id: auth.application.as_ref().map(|app| app.application_id),
        auth,
    })
}

fn root_argument<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a Value> {
    ctx.selection
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .map(|(_, value)| value)
}

fn argument_object(ctx: &OperationContext<'_>, name: &str) -> Result<Value, GraphQlError> {
    match root_argument(ctx, name) {
        Some(value) if value.is_object() => Ok(value.clone()),
        _ => Err(GraphQlError::validation(format!(
            "{name} must be an object"
        ))),
    }
}

fn defined(value: Option<&Value>) -> bool {
    !matches!(value, None | Some(Value::Null))
}

fn field<'a>(object: &'a Value, name: &str) -> Option<&'a Value> {
    object.get(name).filter(|value| !value.is_null())
}

fn text_field<'a>(object: &'a Value, name: &str) -> Option<&'a str> {
    field(object, name).and_then(Value::as_str)
}

fn bool_field(object: &Value, name: &str) -> Option<bool> {
    field(object, name).and_then(Value::as_bool)
}

fn uuid_field(object: &Value, name: &str) -> Result<Option<Uuid>, GraphQlError> {
    let Some(raw) = field(object, name) else {
        return Ok(None);
    };

    let Some(text) = raw.as_str() else {
        return Err(GraphQlError::validation(format!(
            "{name} must be a UUID string"
        )));
    };

    Uuid::parse_str(text)
        .map(Some)
        .map_err(|_| GraphQlError::validation(format!("{name} must be a valid UUID")))
}

pub fn resolve_stream_owner(
    application_id: Option<Uuid>,
    workspace_member_id: Option<Uuid>,
) -> Result<RunStreamOwner, GraphQlError> {
    if let Some(application_id) = application_id {
        return Ok(RunStreamOwner::Application {
            application_id,
            workspace_member_id,
        });
    }

    if let Some(workspace_member_id) = workspace_member_id {
        return Ok(RunStreamOwner::WorkspaceMember {
            workspace_member_id,
        });
    }

    Err(errors::invalid_agent_input(
        "runId needs a workspace member session or an application access token",
    ))
}

pub fn stream_owner_key(owner: RunStreamOwner) -> String {
    match owner {
        RunStreamOwner::Application {
            application_id,
            workspace_member_id,
        } => format!(
            "{application_id}:{}",
            workspace_member_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| APPLICATION_ONLY_CALLER.to_string())
        ),
        RunStreamOwner::WorkspaceMember {
            workspace_member_id,
        } => format!("{WORKSPACE_MEMBER_OWNER_PREFIX}:{workspace_member_id}"),
    }
}

pub fn run_channel_id(owner: RunStreamOwner, run_id: Uuid) -> Uuid {
    llm::name_based_uuid(
        RUN_CHANNEL_ID_NAMESPACE,
        &format!("{}:{run_id}", stream_owner_key(owner)),
    )
}

pub fn run_thread_id(application_id: Uuid, agent_id: Uuid, thread_key: &str) -> Uuid {
    llm::name_based_uuid(
        RUN_THREAD_ID_NAMESPACE,
        &format!("{application_id}:{agent_id}:{thread_key}"),
    )
}

pub fn assert_can_run_as(
    run_as_workspace_member_id: Option<Uuid>,
    application_id: Option<Uuid>,
    request_user_workspace_id: Option<Uuid>,
    request_workspace_member_id: Option<Uuid>,
) -> Result<(), GraphQlError> {
    let Some(run_as) = run_as_workspace_member_id else {
        return Ok(());
    };

    if application_id.is_none() {
        return Err(errors::run_as_workspace_member_not_allowed(
            "Running an agent as a workspace member requires an application access token",
        ));
    }

    if request_user_workspace_id.is_some() && request_workspace_member_id != Some(run_as) {
        return Err(errors::run_as_workspace_member_not_allowed(
            "An application token issued for a user can only run an agent as that user",
        ));
    }

    Ok(())
}

pub fn caller_reaches_application(
    application_id: Option<Uuid>,
    agent_application_id: Option<Uuid>,
    workspace_custom_application_id: Option<Uuid>,
) -> bool {
    match application_id {
        None => true,
        Some(application_id) => {
            workspace_custom_application_id == Some(application_id)
                || agent_application_id == Some(application_id)
        }
    }
}

pub fn message_holds_payload(message: &Value) -> bool {
    let has_content = text_field(message, "content").is_some_and(|content| !content.is_empty());
    let has_attachments = field(message, "attachments")
        .and_then(Value::as_array)
        .is_some_and(|attachments| !attachments.is_empty());

    has_content || has_attachments
}

pub fn message_list(
    value: Option<&Value>,
    empty_message: &str,
) -> Result<Vec<Value>, GraphQlError> {
    let Some(value) = value else {
        return Err(errors::invalid_agent_input(empty_message));
    };

    let Some(messages) = value.as_array() else {
        return Err(errors::invalid_agent_input(empty_message));
    };

    let holds_payload = !messages.is_empty() && messages.iter().all(message_holds_payload);

    if !holds_payload {
        return Err(errors::invalid_agent_input(empty_message));
    }

    Ok(messages.clone())
}

pub fn resolve_run_messages(input: &Value) -> Result<Vec<Value>, GraphQlError> {
    let given = RUN_AGENT_MESSAGE_SOURCES
        .iter()
        .filter(|key| defined(input.get(key)))
        .count();

    if given != 1 {
        return Err(errors::invalid_agent_input(
            errors::RUN_AGENT_ONE_SOURCE_MESSAGE,
        ));
    }

    if defined(input.get("prompt")) {
        let Some(prompt) = text_field(input, "prompt") else {
            return Err(errors::invalid_agent_input(
                errors::RUN_AGENT_EMPTY_PROMPT_MESSAGE,
            ));
        };

        if prompt.trim().is_empty() {
            return Err(errors::invalid_agent_input(
                errors::RUN_AGENT_EMPTY_PROMPT_MESSAGE,
            ));
        }

        return Ok(vec![json!({ "role": "user", "content": prompt })]);
    }

    if defined(input.get("messages")) {
        return match field(input, "messages").and_then(Value::as_array) {
            Some(messages) if !messages.is_empty() => Ok(messages.clone()),
            _ => Err(errors::invalid_agent_input(
                errors::RUN_AGENT_EMPTY_MESSAGES_MESSAGE,
            )),
        };
    }

    message_list(field(input, "input"), errors::RUN_AGENT_EMPTY_INPUT_MESSAGE)
}

pub fn assert_thread_key(thread: &Value) -> Result<(), GraphQlError> {
    let is_blank = text_field(thread, "key")
        .map(|key| !key.trim().is_empty())
        .unwrap_or(false);

    if is_blank {
        return Ok(());
    }

    Err(errors::invalid_agent_input(
        errors::RUN_AGENT_THREAD_KEY_MESSAGE,
    ))
}

pub fn assert_only_user_messages(messages: &[Value]) -> Result<(), GraphQlError> {
    let holds_other_roles = messages
        .iter()
        .any(|message| text_field(message, "role") != Some("user"));

    if holds_other_roles {
        return Err(errors::invalid_agent_input(
            errors::RUN_AGENT_CONVERSATION_ROLE_MESSAGE,
        ));
    }

    Ok(())
}

pub fn assert_output_fields(response_format: Option<&Value>) -> Result<(), GraphQlError> {
    let asks_for_json =
        response_format.and_then(|format| text_field(format, "type")) == Some("json");

    if !asks_for_json {
        return Ok(());
    }

    let holds_properties = response_format
        .and_then(|format| field(format, "schema"))
        .and_then(|schema| field(schema, "properties"))
        .is_some();

    if holds_properties {
        return Ok(());
    }

    Err(errors::invalid_agent_input(
        errors::RUN_AGENT_NO_OUTPUT_FIELDS_MESSAGE,
    ))
}

pub fn run_agent_result(
    thread_id: Uuid,
    run_id: Uuid,
    status: &str,
    result: Option<&Value>,
    error: Option<&str>,
) -> Value {
    json!({
        "__typename": "RunAgentResult",
        "threadId": thread_id.to_string(),
        "runId": run_id.to_string(),
        "status": status,
        "result": result.cloned().unwrap_or(Value::Null),
        "error": error.map(Value::from).unwrap_or(Value::Null),
        "success": status != RUN_STATUS_FAILED,
    })
}

pub fn read_generated_output(
    status: &str,
    result: Option<&Value>,
    error: Option<&str>,
    is_json_response: bool,
) -> Result<Value, GraphQlError> {
    if status == RUN_STATUS_FAILED {
        return Ok(json!({
            "text": Value::Null,
            "object": Value::Null,
            "error": error.map(Value::from).unwrap_or(Value::Null),
        }));
    }

    let Some(result) = result
        .filter(|value| value.is_object())
        .filter(|_| status == RUN_STATUS_COMPLETED)
    else {
        return Err(errors::agent_execution_failed(
            errors::GENERATION_RUN_WITHOUT_RESULT_MESSAGE.replace("{status}", status),
            None,
        ));
    };

    if is_json_response {
        return Ok(json!({
            "text": Value::Null,
            "object": result.clone(),
            "error": Value::Null,
        }));
    }

    let Some(text) = text_field(result, "response") else {
        return Err(errors::agent_execution_failed(
            errors::GENERATION_COMPLETED_WITHOUT_TEXT_MESSAGE,
            None,
        ));
    };

    Ok(json!({
        "text": text,
        "object": Value::Null,
        "error": Value::Null,
    }))
}

pub fn generate_result(run_id: Uuid, output: &Value, usage: &llm::TokenUsage) -> Value {
    json!({
        "__typename": "GenerateResult",
        "success": field(output, "error").is_none(),
        "text": output.get("text").cloned().unwrap_or(Value::Null),
        "object": output.get("object").cloned().unwrap_or(Value::Null),
        "error": output.get("error").cloned().unwrap_or(Value::Null),
        "runId": run_id.to_string(),
        "usage": {
            "__typename": "AiRunUsage",
            "inputTokens": usage.input_tokens,
            "outputTokens": usage.output_tokens,
        },
    })
}

pub fn stop_request_key(workspace_id: Uuid, channel_id: Uuid) -> String {
    format!("{STOP_REQUEST_KEY_PREFIX}:{workspace_id}:{channel_id}")
}

pub fn stop_channel_name(workspace_id: Uuid, channel_id: Uuid) -> String {
    format!("{STOP_CHANNEL_PREFIX}:{workspace_id}:{channel_id}")
}

pub async fn request_stop(
    redis: &redis::Client,
    workspace_id: Uuid,
    channel_id: Uuid,
) -> Result<(), GraphQlError> {
    use redis::AsyncCommands;

    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(internal)?;
    let _: () = conn
        .set_ex(
            stop_request_key(workspace_id, channel_id),
            STOP_REQUEST_MARKER,
            step_loop::STOP_REQUEST_TTL_SECONDS,
        )
        .await
        .map_err(internal)?;
    let _: () = conn
        .publish(stop_channel_name(workspace_id, channel_id), STOP_MESSAGE)
        .await
        .map_err(internal)?;

    Ok(())
}

pub async fn stop_was_requested(
    redis: &redis::Client,
    workspace_id: Uuid,
    channel_id: Uuid,
) -> Result<bool, GraphQlError> {
    use redis::AsyncCommands;

    let mut conn = redis
        .get_multiplexed_async_connection()
        .await
        .map_err(internal)?;
    let found: i64 = conn
        .exists(stop_request_key(workspace_id, channel_id))
        .await
        .map_err(internal)?;

    Ok(found > 0)
}

fn spawn_stop_watcher(
    redis: &redis::Client,
    workspace_id: Uuid,
    channel_id: Uuid,
    is_aborted: Arc<AtomicBool>,
) -> tokio::task::JoinHandle<()> {
    let redis = redis.clone();

    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(STOP_POLL_INTERVAL_MS)).await;

            if stop_was_requested(&redis, workspace_id, channel_id)
                .await
                .is_ok_and(|requested| requested)
            {
                is_aborted.store(true, Ordering::Relaxed);
                return;
            }
        }
    })
}

pub async fn load_agent(
    pool: &PgPool,
    workspace_id: Uuid,
    universal_identifier: Uuid,
) -> Result<Option<AgentRow>, GraphQlError> {
    let row = sqlx::query(
        "SELECT id, label, \"isActive\", \"applicationId\", \"modelId\", \"responseFormat\" \
         FROM core.agent WHERE \"universalIdentifier\" = $1 AND \"workspaceId\" = $2 \
           AND \"deletedAt\" IS NULL",
    )
    .bind(universal_identifier)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some(AgentRow {
        id: row.try_get::<Uuid, _>("id").map_err(internal)?,
        label: row
            .try_get::<Option<String>, _>("label")
            .map_err(internal)?
            .unwrap_or_default(),
        is_active: row
            .try_get::<Option<bool>, _>("isActive")
            .map_err(internal)?
            .unwrap_or(false),
        application_id: row
            .try_get::<Option<Uuid>, _>("applicationId")
            .map_err(internal)?,
        model_id: row
            .try_get::<Option<String>, _>("modelId")
            .map_err(internal)?,
        response_format: row
            .try_get::<Option<Value>, _>("responseFormat")
            .map_err(internal)?,
    }))
}

pub(crate) async fn workspace_custom_application_id(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row =
        sqlx::query("SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1")
            .bind(workspace_id)
            .fetch_optional(pool)
            .await
            .map_err(internal)?;

    Ok(row
        .map(|row| row.try_get::<Option<Uuid>, _>(0).map_err(internal))
        .transpose()?
        .flatten())
}

async fn application_holds_role(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row = sqlx::query(
        "SELECT id FROM core.role WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2 LIMIT 1",
    )
    .bind(workspace_id)
    .bind(application_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    Ok(row.is_some())
}

async fn application_exists(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row = sqlx::query(
        "SELECT id FROM core.application WHERE id = $1 AND \"workspaceId\" = $2 \
           AND \"deletedAt\" IS NULL",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    Ok(row.is_some())
}

async fn create_run_thread(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    member_id: Option<Uuid>,
    title: &str,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{THREAD}\" (id, \"workspaceMemberId\", title) \
         VALUES ($1, $2, $3) ON CONFLICT (id) DO NOTHING",
        THREAD = turns::THREAD_TABLE
    )))
    .bind(thread_id)
    .bind(member_id)
    .bind(title)
    .execute(pool)
    .await
    .map_err(internal)?;

    Ok(())
}

async fn thread_history(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Vec<llm::ChatMessage>, GraphQlError> {
    let history = turns::message_texts(pool, schema, thread_id).await?;

    Ok(history
        .into_iter()
        .filter(|(role, _)| role != turns::ROLE_SYSTEM)
        .map(|(role, body)| {
            let provider_role = if role == turns::ROLE_ASSISTANT {
                "assistant"
            } else {
                "user"
            };

            llm::ChatMessage::new(provider_role, body)
        })
        .collect())
}

fn provider_messages(messages: &[Value]) -> Vec<llm::ChatMessage> {
    messages
        .iter()
        .map(|message| {
            llm::ChatMessage::new(
                text_field(message, "role").unwrap_or("user"),
                text_field(message, "content").unwrap_or_default(),
            )
        })
        .collect()
}

async fn record_run_input(c: &Caller<'_>, spec: &RunSpec<'_>) -> Result<(), GraphQlError> {
    let Some(thread_id) = spec.thread_id else {
        return Ok(());
    };

    for message in &spec.messages {
        let message_id = Uuid::new_v4();
        let role = if message.role == turns::ROLE_ASSISTANT {
            turns::ROLE_ASSISTANT
        } else {
            turns::ROLE_USER
        };

        turns::insert_message(
            c.pool,
            &c.schema,
            &turns::NewMessage {
                message_id,
                thread_id,
                turn_id: Some(spec.run_id),
                role,
                status: Some(turns::MESSAGE_SENT),
                sender_workspace_member_id: c.member_id,
                sender_application_id: c.application_id,
            },
        )
        .await?;
        turns::insert_parts(
            c.pool,
            &c.schema,
            message_id,
            &[json!({ "type": "text", "text": message.content })],
        )
        .await?;
    }

    Ok(())
}

async fn record_run_output(
    c: &Caller<'_>,
    spec: &RunSpec<'_>,
    parts: &[Value],
) -> Result<(), GraphQlError> {
    let Some(thread_id) = spec.thread_id else {
        return Ok(());
    };
    let assistant_message_id = llm::assistant_message_id(&spec.run_id.to_string());

    turns::upsert_assistant_message(
        c.pool,
        &c.schema,
        assistant_message_id,
        thread_id,
        spec.run_id,
    )
    .await?;
    turns::replace_message_parts(c.pool, &c.schema, assistant_message_id, parts).await
}

async fn run_turn(
    c: &Caller<'_>,
    provider: &dyn llm::LlmProvider,
    spec: &RunSpec<'_>,
) -> Result<step_loop::LoopOutcome, GraphQlError> {
    turns::insert_turn(
        c.pool,
        &c.schema,
        spec.run_id,
        spec.thread_id,
        turns::TURN_RUNNING,
        Some(spec.model_id),
        turns::TurnActor {
            workspace_member_id: c.member_id,
            application_id: c.application_id,
        },
    )
    .await?;
    record_run_input(c, spec).await?;

    let request = llm::ProviderRequest {
        model_id: spec.model_id.to_string(),
        sdk_package: llm::AI_SDK_ANTHROPIC.to_string(),
        system_prompt: chat::CHAT_SYSTEM_PROMPT.to_string(),
        context_messages: spec.context_messages.clone(),
        messages: spec.messages.clone(),
        tools: Vec::new(),
        tool_choice: "auto",
        prompt_cache_key: Some(spec.prompt_cache_key.clone()),
        is_aborted: Arc::clone(&spec.is_aborted),
    };
    let outcome = step_loop::Loop {
        provider,
        redis: c.redis,
        pool: c.pool,
        billing: step_loop::Billing {
            workspace_id: c.workspace_id,
            user_workspace_id: c.user_workspace_id,
            model_id: spec.model_id,
        },
        request,
        assistant_message_id: llm::assistant_message_id(&spec.run_id.to_string()),
        chat: None,
        turn: Some(step_loop::TurnSink {
            schema: c.schema.as_str(),
            turn_id: spec.run_id,
            thread_id: spec.thread_id,
        }),
        agent_id: spec.agent_id,
        is_built_in_assistant: spec.agent_id.is_none(),
        context_window_tokens: None,
        offered_pausing_tool_names: Some(Vec::new()),
        max_steps: step_loop::MAX_STEPS,
        should_stop_after_step: None,
    }
    .run()
    .await?;

    record_run_output(c, spec, &outcome.parts).await?;
    turns::finish_turn(
        c.pool,
        &c.schema,
        spec.run_id,
        outcome.turn_status(),
        outcome.turn_error().as_ref(),
        Some(spec.model_id),
    )
    .await?;

    Ok(outcome)
}

pub fn settled_status(outcome: &step_loop::LoopOutcome) -> &'static str {
    if outcome.is_aborted || outcome.stream_error.is_some() || outcome.stop_reason.is_some() {
        return RUN_STATUS_FAILED;
    }

    if outcome.is_paused {
        return RUN_STATUS_SUSPENDED;
    }

    RUN_STATUS_COMPLETED
}

pub fn settled_error(outcome: &step_loop::LoopOutcome) -> Option<String> {
    if let Some(error) = outcome.stream_error.as_ref() {
        return Some(error.message.clone());
    }

    if outcome.is_aborted {
        return Some(step_loop::AGENT_RUN_STOPPED_ERROR.to_string());
    }

    outcome
        .stop_reason
        .map(|_| step_loop::AGENT_RUN_OUT_OF_CREDITS_ERROR.to_string())
}

pub async fn run_agent(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let c = caller(ctx)?;
    access::assert_caller_has_ai_flag(c.state, c.auth)
        .await
        .map_err(|_| errors::permission_flag_denied())?;
    let input = argument_object(ctx, "input")?;
    let messages = resolve_run_messages(&input)?;
    let thread = field(&input, "thread");

    if let Some(thread) = thread {
        assert_thread_key(thread)?;
        assert_only_user_messages(&messages)?;
    }

    let raw_agent_id = text_field(&input, "agentUniversalIdentifier").ok_or_else(|| {
        GraphQlError::validation("agentUniversalIdentifier must be a UUID string")
    })?;
    let agent_universal_identifier = Uuid::parse_str(raw_agent_id)
        .map_err(|_| GraphQlError::validation("agentUniversalIdentifier must be a valid UUID"))?;
    let agent = load_agent(c.pool, c.workspace_id, agent_universal_identifier)
        .await?
        .ok_or_else(|| errors::agent_not_found(raw_agent_id))?;

    if !agent.is_active {
        return Err(errors::agent_is_inactive(raw_agent_id));
    }

    let custom_application_id = workspace_custom_application_id(c.pool, c.workspace_id).await?;

    if !caller_reaches_application(
        c.application_id,
        agent.application_id,
        custom_application_id,
    ) {
        return Err(errors::run_agent_not_allowed(format!(
            "Agent {raw_agent_id} belongs to another application"
        )));
    }

    if let Some(application_id) = agent.application_id {
        if !application_exists(c.pool, c.workspace_id, application_id).await? {
            return Err(GraphQlError::new(
                format!("Application {application_id} not found for agent {raw_agent_id}"),
                NOT_FOUND,
            ));
        }
    }

    let run_as = uuid_field(&input, "runAsWorkspaceMemberId")?;
    assert_can_run_as(run_as, c.application_id, c.user_workspace_id, c.member_id)?;

    let thread_id = match (thread, c.application_id) {
        (Some(thread), Some(application_id)) => run_thread_id(
            application_id,
            agent.id,
            text_field(thread, "key").unwrap_or_default(),
        ),
        (Some(_), None) => {
            return Err(errors::run_agent_not_allowed(
                "Continuing a conversation requires an application access token",
            ))
        }
        (None, _) => Uuid::new_v4(),
    };
    let title = thread
        .and_then(|thread| text_field(thread, "title"))
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(agent.label.as_str());
    let is_continuing = thread.is_some();
    let history = if is_continuing {
        thread_history(c.pool, &c.schema, thread_id).await?
    } else {
        Vec::new()
    };
    assert_output_fields(field(&input, "responseFormat").or(agent.response_format.as_ref()))?;

    if !is_continuing {
        create_run_thread(c.pool, &c.schema, thread_id, c.member_id, title).await?;
    }

    let run_id = Uuid::new_v4();
    let model_id = llm::resolve_model(agent.model_id.as_deref())?;
    let is_aborted = Arc::new(AtomicBool::new(false));
    let provider = llm::provider_from_env();
    let spec = RunSpec {
        model_id: &model_id,
        run_id,
        thread_id: Some(thread_id),
        agent_id: Some(agent.id),
        prompt_cache_key: format!("run-agent:{agent_universal_identifier}"),
        context_messages: history,
        messages: provider_messages(&messages),
        is_aborted: Arc::clone(&is_aborted),
    };
    let outcome = run_turn(&c, provider.as_ref(), &spec).await?;
    let status = settled_status(&outcome);
    let error = settled_error(&outcome);
    let result = (status == RUN_STATUS_COMPLETED).then(|| json!({ "response": outcome.text }));

    if bool_field(&input, "waitForCompletion") == Some(false) {
        return Ok(run_agent_result(
            thread_id,
            run_id,
            RUN_STATUS_RUNNING,
            None,
            None,
        ));
    }

    Ok(run_agent_result(
        thread_id,
        run_id,
        status,
        result.as_ref(),
        error.as_deref(),
    ))
}

pub async fn generate(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let c = caller(ctx)?;
    access::assert_caller_has_ai_flag(c.state, c.auth)
        .await
        .map_err(|_| errors::permission_flag_denied())?;
    let input = argument_object(ctx, "input")?;
    let messages = message_list(
        field(&input, "input"),
        errors::RUN_AGENT_EMPTY_INPUT_MESSAGE,
    )?;
    let response_format = field(&input, "responseFormat");
    let is_json_response =
        response_format.and_then(|format| text_field(format, "type")) == Some("json");

    assert_output_fields(response_format)?;

    if let Some(application_id) = c.application_id {
        if !application_holds_role(c.pool, c.workspace_id, application_id).await? {
            return Err(errors::run_agent_not_allowed(
                errors::RUN_AGENT_NEEDS_DEFAULT_ROLE_MESSAGE,
            ));
        }
    }

    let Some(run_id) = uuid_field(&input, "runId")? else {
        return run_and_report_generate(
            &c,
            &input,
            &messages,
            is_json_response,
            Uuid::new_v4(),
            Arc::new(AtomicBool::new(false)),
        )
        .await;
    };
    let owner = resolve_stream_owner(c.application_id, c.member_id)?;
    let channel_id = run_channel_id(owner, run_id);

    if turns::turn_exists(c.pool, &c.schema, run_id).await? {
        return Err(errors::invalid_agent_input(
            errors::RUN_ALREADY_EXISTS_MESSAGE.replace("{runId}", &run_id.to_string()),
        ));
    }

    let output =
        run_followed_generate(&c, &input, run_id, channel_id, &messages, is_json_response).await?;

    stream::publish_event(
        c.redis,
        c.workspace_id,
        channel_id,
        &json!({ "type": STREAM_ENDED_EVENT, "turnId": run_id.to_string() }),
    )
    .await?;

    Ok(output)
}

async fn run_followed_generate(
    c: &Caller<'_>,
    input: &Value,
    run_id: Uuid,
    channel_id: Uuid,
    messages: &[Value],
    is_json_response: bool,
) -> Result<Value, GraphQlError> {
    let is_aborted = Arc::new(AtomicBool::new(false));

    if stop_was_requested(c.redis, c.workspace_id, channel_id).await? {
        is_aborted.store(true, Ordering::Relaxed);
    }

    let watcher = spawn_stop_watcher(c.redis, c.workspace_id, channel_id, Arc::clone(&is_aborted));
    let result =
        run_and_report_generate(c, input, messages, is_json_response, run_id, is_aborted).await;

    watcher.abort();

    result
}

async fn run_and_report_generate(
    c: &Caller<'_>,
    input: &Value,
    messages: &[Value],
    is_json_response: bool,
    run_id: Uuid,
    is_aborted: Arc<AtomicBool>,
) -> Result<Value, GraphQlError> {
    let model_id = llm::resolve_model(text_field(input, "modelId"))?;
    let provider = llm::provider_from_env();
    let spec = RunSpec {
        model_id: &model_id,
        run_id,
        thread_id: None,
        agent_id: None,
        prompt_cache_key: format!("ai-generate:{}", c.workspace_id),
        context_messages: Vec::new(),
        messages: provider_messages(messages),
        is_aborted,
    };
    let outcome = run_turn(c, provider.as_ref(), &spec).await?;
    let status = settled_status(&outcome);
    let error = settled_error(&outcome);
    let result = (status == RUN_STATUS_COMPLETED).then(|| json!({ "response": outcome.text }));
    let output =
        read_generated_output(status, result.as_ref(), error.as_deref(), is_json_response)?;

    Ok(generate_result(run_id, &output, &outcome.usage))
}

pub async fn stop_generate(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let c = caller(ctx)?;
    access::assert_caller_has_ai_flag(c.state, c.auth)
        .await
        .map_err(|_| errors::permission_flag_denied())?;
    let input = argument_object(ctx, "input")?;
    let run_id = uuid_field(&input, "runId")?
        .ok_or_else(|| GraphQlError::validation("runId must be a UUID string"))?;
    let owner = resolve_stream_owner(c.application_id, c.member_id)?;
    let channel_id = run_channel_id(owner, run_id);

    request_stop(c.redis, c.workspace_id, channel_id).await?;

    Ok(Value::Bool(true))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn vector(id: &str) -> Uuid {
        Uuid::parse_str(id).unwrap_or_else(|error| panic!("fixture uuid {id}: {error}"))
    }

    fn keys(value: &Value) -> Vec<String> {
        value
            .as_object()
            .map(|object| {
                object
                    .keys()
                    .cloned()
                    .collect::<BTreeSet<String>>()
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn the_run_thread_id_is_the_references_uuidv5_over_app_agent_and_key() {
        let application = vector("11111111-2222-3333-4444-555555555555");
        let agent = vector("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee");

        assert_eq!(
            run_thread_id(application, agent, "slack-thread-1"),
            vector("bbb9b6a3-7333-5032-8fba-3b5952c28319")
        );
        assert_ne!(
            run_thread_id(application, agent, "slack-thread-2"),
            run_thread_id(application, agent, "slack-thread-1"),
            "the thread key is part of the uuid name"
        );
        assert_eq!(
            run_thread_id(application, agent, "slack-thread-1").get_version_num(),
            5
        );
    }

    #[test]
    fn each_owner_kind_gets_its_own_run_channel() {
        let member = vector("11111111-1111-1111-1111-111111111111");
        let application = vector("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee");
        let run = vector("22222222-2222-2222-2222-222222222222");
        let member_owner = RunStreamOwner::WorkspaceMember {
            workspace_member_id: member,
        };
        let app_only = RunStreamOwner::Application {
            application_id: application,
            workspace_member_id: None,
        };
        let app_and_member = RunStreamOwner::Application {
            application_id: application,
            workspace_member_id: Some(member),
        };

        assert_eq!(
            stream_owner_key(member_owner),
            format!("workspaceMember:{member}")
        );
        assert_eq!(
            stream_owner_key(app_only),
            format!("{application}:application")
        );
        assert_eq!(
            run_channel_id(member_owner, run),
            vector("f1734ea2-3ddc-5dc2-99ba-c6e3130c1e09")
        );
        assert_eq!(
            run_channel_id(app_only, run),
            vector("41a47c71-aba0-54b3-904e-cb6b77a1c66d")
        );
        assert_eq!(
            run_channel_id(app_and_member, run),
            vector("3de156b3-d5dc-56f0-9af0-1bb231bb662a")
        );
        assert_ne!(
            run_channel_id(member_owner, run),
            run_channel_id(app_and_member, run),
            "a member session and an application call for the same member stay separate"
        );
    }

    #[test]
    fn a_caller_with_neither_member_nor_application_has_no_channel() {
        let error = resolve_stream_owner(None, None).expect_err("no owner resolves");

        assert_eq!(
            error.message,
            "runId needs a workspace member session or an application access token"
        );
        assert_eq!(errors::ai_code(&error), Some(errors::INVALID_AGENT_INPUT));
        assert_eq!(error.code, "BAD_USER_INPUT");
    }

    #[test]
    fn exactly_one_of_input_prompt_or_messages_is_accepted() {
        let too_many = json!({ "input": [{"role": "user", "content": "a"}], "prompt": "b" });
        let error = resolve_run_messages(&too_many).expect_err("two sources are refused");

        assert_eq!(error.message, errors::RUN_AGENT_ONE_SOURCE_MESSAGE);
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::INVALID_AGENT_INPUT),
            "the refusal is the service invalid-input code, not a schema error"
        );
        assert_eq!(
            resolve_run_messages(&json!({}))
                .expect_err("no source is refused")
                .message,
            errors::RUN_AGENT_ONE_SOURCE_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(
                &json!({ "prompt": null, "input": [{"role": "user", "content": "a"}] })
            )
            .expect("a null source does not count"),
            vec![json!({"role": "user", "content": "a"})]
        );
    }

    #[test]
    fn each_message_source_has_its_own_empty_value_refusal() {
        assert_eq!(
            resolve_run_messages(&json!({ "prompt": "   " }))
                .expect_err("a blank prompt is refused")
                .message,
            errors::RUN_AGENT_EMPTY_PROMPT_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(&json!({ "prompt": 7 }))
                .expect_err("a non-string prompt is refused")
                .message,
            errors::RUN_AGENT_EMPTY_PROMPT_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(&json!({ "messages": [] }))
                .expect_err("an empty messages array is refused")
                .message,
            errors::RUN_AGENT_EMPTY_MESSAGES_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(&json!({ "input": [{"role": "user", "content": ""}] }))
                .expect_err("a contentless input message is refused")
                .message,
            errors::RUN_AGENT_EMPTY_INPUT_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(&json!({ "input": [] }))
                .expect_err("an empty input array is refused")
                .message,
            errors::RUN_AGENT_EMPTY_INPUT_MESSAGE
        );
        assert_eq!(
            resolve_run_messages(&json!({
                "input": [{"role": "user", "content": "", "attachments": [{"id": "f"}]}]
            }))
            .expect("an attachment carries the message"),
            vec![json!({"role": "user", "content": "", "attachments": [{"id": "f"}]})]
        );
    }

    #[test]
    fn a_conversation_needs_a_key_and_only_user_messages() {
        assert!(assert_thread_key(&json!({ "key": "thread-1" })).is_ok());
        assert_eq!(
            assert_thread_key(&json!({ "key": "  " }))
                .expect_err("a blank key is refused")
                .message,
            errors::RUN_AGENT_THREAD_KEY_MESSAGE
        );
        assert_eq!(
            assert_thread_key(&json!({}))
                .expect_err("a missing key is refused")
                .message,
            errors::RUN_AGENT_THREAD_KEY_MESSAGE
        );
        assert!(assert_only_user_messages(&[json!({ "role": "user" })]).is_ok());
        assert_eq!(
            assert_only_user_messages(&[json!({ "role": "user" }), json!({ "role": "assistant" })])
                .expect_err("a replayed reply is refused")
                .message,
            errors::RUN_AGENT_CONVERSATION_ROLE_MESSAGE
        );
    }

    #[test]
    fn a_json_response_format_needs_output_fields() {
        assert!(assert_output_fields(None).is_ok());
        assert!(assert_output_fields(Some(&json!({ "type": "text" }))).is_ok());
        assert!(assert_output_fields(Some(&json!({
            "type": "json",
            "schema": { "properties": { "answer": { "type": "string" } } }
        })))
        .is_ok());
        assert_eq!(
            assert_output_fields(Some(&json!({ "type": "json" })))
                .expect_err("a schema-less json format is refused")
                .message,
            errors::RUN_AGENT_NO_OUTPUT_FIELDS_MESSAGE
        );
    }

    #[test]
    fn only_a_failed_run_answers_unsuccessful() {
        let thread = vector("11111111-1111-1111-1111-111111111111");
        let run = vector("22222222-2222-2222-2222-222222222222");

        for status in RUN_STATUSES {
            let value = run_agent_result(thread, run, status, None, None);

            assert_eq!(value["success"], json!(status != RUN_STATUS_FAILED));
            assert_eq!(value["status"], status);
            assert!(value["result"].is_null());
            assert!(value["error"].is_null());
            assert_eq!(keys(&value), sorted(&RUN_AGENT_RESULT_KEYS));
        }

        let failed = run_agent_result(
            thread,
            run,
            RUN_STATUS_FAILED,
            None,
            Some(step_loop::AGENT_RUN_OUT_OF_CREDITS_ERROR),
        );

        assert_eq!(failed["success"], json!(false));
        assert_eq!(failed["error"], step_loop::AGENT_RUN_OUT_OF_CREDITS_ERROR);
    }

    #[test]
    fn the_generated_output_branches_match_the_reference() {
        let failed = read_generated_output(RUN_STATUS_FAILED, None, Some("boom"), false)
            .expect("a failed run answers its error");

        assert_eq!(
            failed,
            json!({ "text": null, "object": null, "error": "boom" })
        );
        assert_eq!(
            read_generated_output(RUN_STATUS_FAILED, None, None, false)
                .expect("a failed run without a message still answers")["error"],
            Value::Null
        );

        let suspended = read_generated_output(RUN_STATUS_SUSPENDED, None, None, false)
            .expect_err("a suspended run holds no result");

        assert_eq!(
            suspended.message,
            "A run without a conversation ended SUSPENDED without a result"
        );
        assert_eq!(
            errors::ai_code(&suspended),
            Some(errors::AGENT_EXECUTION_FAILED)
        );

        let json_run = read_generated_output(
            RUN_STATUS_COMPLETED,
            Some(&json!({ "answer": "42" })),
            None,
            true,
        )
        .expect("a json run answers its object");

        assert_eq!(
            json_run,
            json!({ "text": null, "object": { "answer": "42" }, "error": null })
        );
        assert_eq!(
            read_generated_output(
                RUN_STATUS_COMPLETED,
                Some(&json!({ "response": "hello" })),
                None,
                false,
            )
            .expect("a text run answers its response field"),
            json!({ "text": "hello", "object": null, "error": null })
        );
        assert_eq!(
            read_generated_output(
                RUN_STATUS_COMPLETED,
                Some(&json!({ "other": 1 })),
                None,
                false,
            )
            .expect_err("a completed text run without text fails")
            .message,
            errors::GENERATION_COMPLETED_WITHOUT_TEXT_MESSAGE
        );
    }

    #[test]
    fn the_generate_result_dto_holds_the_reference_keys_and_usage() {
        let output = json!({ "text": "hello", "object": null, "error": null });
        let usage = llm::TokenUsage {
            input_tokens: 10,
            output_tokens: 5,
            cache_read_tokens: 7,
            cache_write_tokens: 3,
            reasoning_tokens: 0,
        };
        let value = generate_result(
            vector("22222222-2222-2222-2222-222222222222"),
            &output,
            &usage,
        );

        assert_eq!(value["success"], json!(true));
        assert_eq!(value["text"], "hello");
        assert_eq!(value["usage"]["inputTokens"], 10);
        assert_eq!(value["usage"]["outputTokens"], 5);
        assert_eq!(keys(&value), sorted(&GENERATE_RESULT_KEYS));
        assert_eq!(keys(&value["usage"]), sorted(&AI_GENERATE_USAGE_KEYS));

        let errored = generate_result(
            vector("22222222-2222-2222-2222-222222222222"),
            &json!({ "text": null, "object": null, "error": "boom" }),
            &llm::TokenUsage::zero(),
        );

        assert_eq!(errored["success"], json!(false));
        assert_eq!(errored["error"], "boom");
    }

    fn sorted(keys: &[&'static str]) -> Vec<String> {
        keys.iter()
            .map(|key| (*key).to_string())
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect()
    }

    #[test]
    fn the_stop_request_uses_the_reference_key_and_channel() {
        let workspace = vector("11111111-1111-1111-1111-111111111111");
        let channel = vector("22222222-2222-2222-2222-222222222222");

        assert_eq!(
            stop_request_key(workspace, channel),
            format!("agent-run-stop-request:{workspace}:{channel}")
        );
        assert_eq!(
            stop_channel_name(workspace, channel),
            format!("agent-run-stop:{workspace}:{channel}")
        );
        assert_eq!(step_loop::STOP_REQUEST_TTL_SECONDS, 3_600);
    }

    #[test]
    fn running_as_a_member_needs_an_application_and_the_same_user() {
        let member = vector("11111111-1111-1111-1111-111111111111");
        let other = vector("22222222-2222-2222-2222-222222222222");
        let application = vector("33333333-3333-3333-3333-333333333333");
        let user_workspace = vector("44444444-4444-4444-4444-444444444444");

        assert!(assert_can_run_as(None, None, None, None).is_ok());
        assert_eq!(
            assert_can_run_as(Some(member), None, None, None)
                .expect_err("a session cannot impersonate a member")
                .message,
            "Running an agent as a workspace member requires an application access token"
        );
        assert_eq!(
            assert_can_run_as(
                Some(member),
                Some(application),
                Some(user_workspace),
                Some(other)
            )
            .expect_err("a user-bound token cannot switch member")
            .message,
            "An application token issued for a user can only run an agent as that user"
        );
        assert!(assert_can_run_as(
            Some(member),
            Some(application),
            Some(user_workspace),
            Some(member)
        )
        .is_ok());
        assert!(
            assert_can_run_as(Some(member), Some(application), None, None).is_ok(),
            "an application token without a user may run as any member"
        );
        assert_eq!(
            errors::ai_code(
                &assert_can_run_as(Some(member), None, None, None)
                    .expect_err("a session cannot impersonate a member")
            ),
            Some(errors::RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED),
            "the impersonation refusal carries the run-as sub-code over FORBIDDEN"
        );
        assert_eq!(
            assert_can_run_as(Some(member), None, None, None)
                .expect_err("a session cannot impersonate a member")
                .code,
            crate::metadata::api::errors::FORBIDDEN
        );
    }

    #[test]
    fn only_the_workspace_custom_application_reaches_every_agent() {
        let custom = vector("11111111-1111-1111-1111-111111111111");
        let other = vector("22222222-2222-2222-2222-222222222222");

        assert!(caller_reaches_application(None, Some(other), Some(custom)));
        assert!(caller_reaches_application(
            Some(custom),
            Some(other),
            Some(custom)
        ));
        assert!(caller_reaches_application(
            Some(other),
            Some(other),
            Some(custom)
        ));
        assert!(
            !caller_reaches_application(Some(other), Some(custom), Some(custom)),
            "a non-custom application reaches its own agents only"
        );
    }

    #[test]
    fn the_loop_outcome_maps_onto_the_reference_run_statuses() {
        let mut outcome = step_loop::LoopOutcome {
            parts: Vec::new(),
            text: String::new(),
            usage: llm::TokenUsage::zero(),
            stop_reason: None,
            is_paused: false,
            is_aborted: false,
            stream_error: None,
        };

        assert_eq!(settled_status(&outcome), RUN_STATUS_COMPLETED);
        assert_eq!(settled_error(&outcome), None);

        outcome.is_paused = true;
        assert_eq!(settled_status(&outcome), RUN_STATUS_SUSPENDED);
        assert_eq!(outcome.turn_status(), turns::TURN_WAITING_FOR_INPUT);

        outcome.is_paused = false;
        outcome.is_aborted = true;
        assert_eq!(settled_status(&outcome), RUN_STATUS_FAILED);
        assert_eq!(
            settled_error(&outcome),
            Some("The run was stopped".to_string())
        );
        assert_eq!(outcome.turn_status(), turns::TURN_CANCELLED);
    }

    #[test]
    fn the_argument_names_are_the_reference_dto_fields() {
        assert_eq!(RUN_AGENT_MESSAGE_SOURCES, ["input", "prompt", "messages"]);
        assert_eq!(
            RUN_STATUSES,
            ["COMPLETED", "SUSPENDED", "FAILED", "RUNNING"]
        );
        assert_eq!(RUN_AGENT_RESULT_KEYS.len(), 7);
        assert_eq!(GENERATE_RESULT_KEYS.len(), 7);
        assert!(AI_GENERATE_USAGE_KEYS.contains(&"inputTokens"));
        assert!(AI_GENERATE_USAGE_KEYS.contains(&"outputTokens"));
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::GraphqlRequestBody;
    use crate::metadata::api::graphql::OperationKind;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use redis::AsyncCommands;
    use sqlx::Row;

    fn sorted(keys: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = keys.iter().map(|key| key.to_string()).collect();
        out.sort();
        out
    }

    fn keys_of(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .map(|object| object.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();
        keys
    }

    fn pin_mock_provider() {
        std::env::set_var(llm::ENV_MODEL_IDS, "openai/gpt-4o-mini");
        std::env::set_var(llm::ENV_DEFAULT_MODEL_ID, "openai/gpt-4o-mini");
        std::env::remove_var(llm::ENV_BASE_URL);
        std::env::remove_var(llm::ENV_API_KEY);
    }

    async fn answer(
        seeded: &SeededWorkspace,
        auth: &AuthContext,
        query: &str,
    ) -> Result<Value, GraphQlError> {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parses the ai run mutation");
        let selected = select_operation(&request).expect("selects the ai operation");
        let ctx = OperationContext {
            state: &seeded.state,
            workspace_id: seeded.workspace_id,
            auth: Some(auth),
            selection: &selected.field,
            variables: &request.variables,
            is_query: selected.kind == OperationKind::Query,
        };

        crate::ai::dispatch(&ctx).await
    }

    struct Ready {
        auth: AuthContext,
        member_id: Uuid,
        application_id: Uuid,
    }

    async fn ready_caller(seeded: &SeededWorkspace) -> Ready {
        let (role_id, application_id) = access::db_tests::fixture_role(seeded).await;
        let object_id = access::db_tests::thread_object_id(seeded).await;
        let caller = access::db_tests::seed_caller(seeded, role_id, application_id).await;
        access::db_tests::grant_ai_flag(seeded, role_id, application_id).await;
        access::db_tests::grant_object_operations(
            seeded,
            role_id,
            application_id,
            object_id,
            true,
            true,
        )
        .await;
        access::db_tests::refresh_permissions(seeded);

        Ready {
            auth: access::db_tests::auth(seeded, &caller),
            member_id: caller.workspace_member_id,
            application_id,
        }
    }

    async fn seed_agent(
        seeded: &SeededWorkspace,
        application_id: Uuid,
        is_active: bool,
        label: &str,
    ) -> Uuid {
        let uid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.agent (name, label, prompt, \"workspaceId\", \"applicationId\", \
             \"universalIdentifier\", \"isActive\", \"modelId\", \"responseFormat\") \
             VALUES ($1, $2, '', $3, $4, $5, $6, 'workspace-default-model', \
                     '{\"type\": \"text\"}'::jsonb)",
        )
        .bind(label.to_lowercase().replace(' ', "-"))
        .bind(label)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(uid)
        .bind(is_active)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserts the agent row");

        uid
    }

    fn run_query(agent_uid: Uuid, prompt: &str) -> String {
        format!(
            "mutation {{ runAgent(input: {{ agentUniversalIdentifier: \"{agent_uid}\", \
             prompt: \"{prompt}\" }}) {{ {} }} }}",
            RUN_AGENT_RESULT_KEYS.join(" ")
        )
    }

    fn generate_query(input: &str, run_id: Option<Uuid>) -> String {
        let run_id = run_id
            .map(|id| format!("runId: \"{id}\", "))
            .unwrap_or_default();

        format!(
            "mutation {{ generate(input: {{{run_id}input: [{{ role: \"user\", content: \"{input}\" \
             }}] }}) {{ {} usage {{ {} }} }} }}",
            GENERATE_RESULT_KEYS.join(" "),
            AI_GENERATE_USAGE_KEYS.join(" ")
        )
    }

    fn stop_query(run_id: Uuid) -> String {
        format!("mutation {{ stopGenerate(input: {{ runId: \"{run_id}\" }}) }}")
    }

    async fn row_count(seeded: &SeededWorkspace, table: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".\"{table}\"",
            seeded.schema_name
        )))
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("counts the rows")
    }

    struct TurnRow {
        status: String,
        is_ended: bool,
        thread_id: Option<Uuid>,
        model_id: Option<String>,
        input_tokens: Option<f64>,
        output_tokens: Option<f64>,
    }

    async fn turn_row(seeded: &SeededWorkspace, turn_id: Uuid) -> TurnRow {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT status, (\"endedAt\" IS NOT NULL) AS is_ended, \"threadId\", \"modelId\", \
             \"inputTokens\"::float8 AS input_tokens, \"outputTokens\"::float8 AS output_tokens \
             FROM \"{}\".\"{}\" WHERE id = $1",
            seeded.schema_name,
            turns::TURN_TABLE
        )))
        .bind(turn_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reads the turn row");

        TurnRow {
            status: row.try_get::<String, _>("status").expect("turn status"),
            is_ended: row
                .try_get::<bool, _>("is_ended")
                .expect("turn ended marker"),
            thread_id: row
                .try_get::<Option<Uuid>, _>("threadId")
                .expect("turn thread id"),
            model_id: row
                .try_get::<Option<String>, _>("modelId")
                .expect("turn model id"),
            input_tokens: row
                .try_get::<Option<f64>, _>("input_tokens")
                .expect("turn input tokens"),
            output_tokens: row
                .try_get::<Option<f64>, _>("output_tokens")
                .expect("turn output tokens"),
        }
    }

    struct ThreadLedger {
        title: Option<String>,
        input_tokens: f64,
        output_tokens: f64,
    }

    async fn thread_ledger(seeded: &SeededWorkspace, thread_id: Uuid) -> ThreadLedger {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT title, \"totalInputTokens\"::float8 AS input_tokens, \
             \"totalOutputTokens\"::float8 AS output_tokens \
             FROM \"{}\".\"{}\" WHERE id = $1",
            seeded.schema_name,
            turns::THREAD_TABLE
        )))
        .bind(thread_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("reads the thread ledger row");

        ThreadLedger {
            title: row
                .try_get::<Option<String>, _>("title")
                .expect("thread title"),
            input_tokens: row
                .try_get::<f64, _>("input_tokens")
                .expect("thread input tokens"),
            output_tokens: row
                .try_get::<f64, _>("output_tokens")
                .expect("thread output tokens"),
        }
    }

    struct MessageRow {
        id: Uuid,
        role: String,
        status: String,
        turn_id: Option<Uuid>,
    }

    async fn message_rows(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<MessageRow> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT id, role, status, \"turnId\" FROM \"{}\".\"{}\" \
             WHERE \"threadId\" = $1 ORDER BY role ASC",
            seeded.schema_name,
            turns::MESSAGE_TABLE
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the message rows");

        rows.into_iter()
            .map(|row| MessageRow {
                id: row.try_get::<Uuid, _>("id").expect("message id"),
                role: row.try_get::<String, _>("role").expect("message role"),
                status: row.try_get::<String, _>("status").expect("message status"),
                turn_id: row
                    .try_get::<Option<Uuid>, _>("turnId")
                    .expect("message turn id"),
            })
            .collect()
    }

    async fn part_texts(seeded: &SeededWorkspace, message_id: Uuid) -> Vec<(String, String)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT type, \"textContent\" FROM \"{}\".\"{}\" WHERE \"messageId\" = $1 \
             ORDER BY \"orderIndex\" ASC",
            seeded.schema_name,
            turns::PART_TABLE
        )))
        .bind(message_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the part rows");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("type").expect("part type"),
                    row.try_get::<Option<String>, _>("textContent")
                        .expect("part text")
                        .unwrap_or_default(),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn a_run_agent_answers_the_dto_and_lands_its_thread_turn_and_reply() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded run agent workspace");
        let caller = ready_caller(&seeded).await;
        let agent_uid = seed_agent(&seeded, caller.application_id, true, "Parity Agent").await;
        let query = run_query(agent_uid, "say hi");

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("runAgent drives the mock provider to a completed run");

        assert_eq!(
            keys_of(&value),
            sorted(&RUN_AGENT_RESULT_KEYS),
            "the RunAgentResult dto key set drifted"
        );
        assert_eq!(value["__typename"], "RunAgentResult");
        assert_eq!(value["status"], json!(RUN_STATUS_COMPLETED));
        assert_eq!(value["success"], json!(true));
        assert!(value["error"].is_null());
        assert_eq!(value["result"]["response"], "mock reply");
        let thread_id = Uuid::parse_str(value["threadId"].as_str().unwrap_or_default())
            .expect("the dto threadId is a uuid");
        let run_id = Uuid::parse_str(value["runId"].as_str().unwrap_or_default())
            .expect("the dto runId is a uuid");
        assert_ne!(
            thread_id, run_id,
            "the thread and the turn are separate rows"
        );

        let ledger = thread_ledger(&seeded, thread_id).await;
        assert_eq!(
            ledger.title.as_deref(),
            Some("Parity Agent"),
            "a thread without a title argument takes the agent label"
        );
        assert_eq!(
            (ledger.input_tokens, ledger.output_tokens),
            (10.0, 5.0),
            "the provider usage is added to the thread totals"
        );

        let turn = turn_row(&seeded, run_id).await;
        assert_eq!(turn.status, turns::TURN_COMPLETED, "a finished run");
        assert!(turn.is_ended, "a final turn status stamps endedAt");
        assert_eq!(
            turn.thread_id,
            Some(thread_id),
            "the turn row is owned by the run thread"
        );
        assert_eq!(
            turn.model_id.as_deref(),
            Some("openai/gpt-4o-mini"),
            "the sentinel model id resolves to the workspace model"
        );
        assert_eq!(
            (turn.input_tokens, turn.output_tokens),
            (Some(10.0), Some(5.0)),
            "the turn row carries the provider usage"
        );

        let messages = message_rows(&seeded, thread_id).await;
        let roles: Vec<&str> = messages.iter().map(|row| row.role.as_str()).collect();
        assert_eq!(
            roles,
            vec![turns::ROLE_ASSISTANT, turns::ROLE_USER],
            "the prompt and the assistant reply both land as sent messages"
        );
        assert!(
            messages.iter().all(|row| row.status == turns::MESSAGE_SENT),
            "a completed run leaves no queued message"
        );
        assert!(
            messages.iter().all(|row| row.turn_id == Some(run_id)),
            "both messages point at the run's turn id"
        );
        let assistant = messages
            .iter()
            .find(|row| row.role == turns::ROLE_ASSISTANT)
            .expect("an assistant message row");
        assert_eq!(
            assistant.id,
            llm::assistant_message_id(&run_id.to_string()),
            "the assistant message id is the reference uuidv5 over the run id"
        );
        assert_eq!(
            part_texts(&seeded, assistant.id).await,
            vec![("text".to_string(), "mock reply".to_string())],
            "the reply part text comes from the provider deltas"
        );
        let prompt = messages
            .iter()
            .find(|row| row.role == turns::ROLE_USER)
            .expect("a prompt message row");
        assert_eq!(
            part_texts(&seeded, prompt.id).await,
            vec![("text".to_string(), "say hi".to_string())],
            "the prompt argument is stored as the user message part"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_archived_agent_is_refused_before_any_run_row_lands() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded archived agent workspace");
        let caller = ready_caller(&seeded).await;
        let agent_uid = seed_agent(&seeded, caller.application_id, false, "Archived Agent").await;
        let before = (
            row_count(&seeded, turns::THREAD_TABLE).await,
            row_count(&seeded, turns::TURN_TABLE).await,
            row_count(&seeded, turns::MESSAGE_TABLE).await,
        );
        let query = run_query(agent_uid, "say hi");

        let error = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("an archived agent cannot be run");

        assert_eq!(
            error.code,
            crate::metadata::api::errors::FORBIDDEN,
            "the archive gate is a forbidden answer"
        );
        assert_eq!(errors::ai_code(&error), Some(errors::AGENT_IS_INACTIVE));
        assert_eq!(error.message, format!("Agent {agent_uid} is archived"));
        assert_eq!(
            error
                .extensions
                .get("userFriendlyMessage")
                .and_then(Value::as_str),
            Some("This agent is archived.")
        );
        assert_eq!(
            errors::extension_keys(&error).join(","),
            "code,subCode,userFriendlyMessage"
        );
        assert_eq!(
            (
                row_count(&seeded, turns::THREAD_TABLE).await,
                row_count(&seeded, turns::TURN_TABLE).await,
                row_count(&seeded, turns::MESSAGE_TABLE).await,
            ),
            before,
            "the archive gate runs ahead of the thread, turn and message inserts"
        );
        assert_eq!(
            row_count(&seeded, turns::THREAD_TABLE).await,
            0,
            "no run thread exists for an archived agent"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_generate_without_a_run_id_answers_raw_usage_and_lands_only_a_turn() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded generate workspace");
        let caller = ready_caller(&seeded).await;
        let query = generate_query("summarise this", None);

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("generate runs the mock provider");

        assert_eq!(
            keys_of(&value),
            sorted(&GENERATE_RESULT_KEYS),
            "the GenerateResult dto key set drifted"
        );
        assert_eq!(value["__typename"], "GenerateResult");
        assert_eq!(value["success"], json!(true));
        assert_eq!(value["text"], "mock reply");
        assert!(value["object"].is_null());
        assert!(value["error"].is_null());
        assert_eq!(
            keys_of(&value["usage"]),
            sorted(&AI_GENERATE_USAGE_KEYS),
            "the usage object exposes the reference field set"
        );
        assert_eq!(value["usage"]["__typename"], "AiRunUsage");
        assert_eq!(value["usage"]["inputTokens"], json!(10));
        assert_eq!(value["usage"]["outputTokens"], json!(5));
        let run_id = Uuid::parse_str(value["runId"].as_str().unwrap_or_default())
            .expect("the dto runId is a uuid");

        let turn = turn_row(&seeded, run_id).await;
        assert_eq!(turn.status, turns::TURN_COMPLETED);
        assert!(
            turn.thread_id.is_none(),
            "a bare generate writes a turn with no thread, unlike runAgent"
        );
        assert_eq!(
            row_count(&seeded, turns::THREAD_TABLE).await,
            0,
            "generate leaves the thread table untouched"
        );
        assert_eq!(
            row_count(&seeded, turns::MESSAGE_TABLE).await,
            0,
            "generate stores no chat messages"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_reused_run_id_is_refused_before_the_new_run_starts() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded reused run workspace");
        let caller = ready_caller(&seeded).await;
        let run_id = Uuid::new_v4();
        turns::insert_turn(
            &seeded.state.core_pool,
            &seeded.schema_name,
            run_id,
            None,
            turns::TURN_RUNNING,
            Some("openai/gpt-4o-mini"),
            turns::TurnActor::member(caller.member_id),
        )
        .await
        .expect("seeds the turn of the earlier run");
        let query = generate_query("summarise this", Some(run_id));

        let error = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect_err("a taken runId cannot start a second run");

        assert_eq!(
            error.code,
            crate::metadata::api::errors::BAD_USER_INPUT,
            "a reused runId is a bad user input answer"
        );
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::INVALID_AGENT_INPUT),
            "the reused runId answers with the reference subCode"
        );
        assert_eq!(
            error.message,
            errors::RUN_ALREADY_EXISTS_MESSAGE.replace("{runId}", &run_id.to_string())
        );
        let turn = turn_row(&seeded, run_id).await;
        assert_eq!(
            turn.status,
            turns::TURN_RUNNING,
            "the refused run leaves the earlier turn untouched and still running"
        );
        assert!(
            !turn.is_ended,
            "the refused run does not stamp endedAt on the earlier turn"
        );
        assert_eq!(
            (turn.input_tokens, turn.output_tokens),
            (None, None),
            "the refused run records no usage columns on the earlier turn"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn stop_generate_marks_the_channel_and_settles_the_run_as_cancelled() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url).await.expect("seeded stop workspace");
        let caller = ready_caller(&seeded).await;
        let run_id = Uuid::new_v4();
        let owner = RunStreamOwner::WorkspaceMember {
            workspace_member_id: caller.member_id,
        };
        let channel_id = run_channel_id(owner, run_id);
        let mut conn = seeded
            .state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("connects to the stop redis");
        let marker_before: Option<String> = conn
            .get(stop_request_key(seeded.workspace_id, channel_id))
            .await
            .expect("reads the stop marker before the call");

        let stopped = answer(&seeded, &caller.auth, stop_query(run_id).as_str())
            .await
            .expect("stopGenerate answers for a run the caller owns");

        assert_eq!(
            stopped,
            json!(true),
            "stopGenerate answers the boolean true"
        );
        assert!(
            marker_before.is_none(),
            "the stop key for a fresh run channel starts absent"
        );
        let marker: Option<String> = conn
            .get(stop_request_key(seeded.workspace_id, channel_id))
            .await
            .expect("reads the stop marker after the call");
        assert_eq!(
            marker.as_deref(),
            Some(STOP_REQUEST_MARKER),
            "the stop request key holds the reference marker, not the message text"
        );
        let ttl: i64 = conn
            .ttl(stop_request_key(seeded.workspace_id, channel_id))
            .await
            .expect("reads the stop marker ttl");
        assert!(
            ttl > 0 && ttl <= step_loop::STOP_REQUEST_TTL_SECONDS as i64,
            "the stop marker is written with an expiry, got {ttl}"
        );

        let value = answer(
            &seeded,
            &caller.auth,
            generate_query("summarise this", Some(run_id)).as_str(),
        )
        .await
        .expect("the followed generate honours the stop marker");

        assert_eq!(value["success"], json!(false), "a stopped run fails");
        assert!(value["text"].is_null(), "a stopped run has no text");
        assert!(value["object"].is_null());
        assert_eq!(value["error"], json!(step_loop::AGENT_RUN_STOPPED_ERROR));
        assert_eq!(
            value["runId"],
            json!(run_id.to_string()),
            "a followed run keeps the caller's runId"
        );
        assert_eq!(
            (
                value["usage"]["inputTokens"].as_i64(),
                value["usage"]["outputTokens"].as_i64()
            ),
            (Some(0), Some(0)),
            "a stopped run records no provider usage"
        );
        let turn = turn_row(&seeded, run_id).await;
        assert_eq!(
            turn.status,
            turns::TURN_CANCELLED,
            "the stopped turn settles as cancelled, not failed"
        );
        assert!(turn.is_ended, "a cancelled turn is final");

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_run_that_declines_waiting_answers_running_after_its_rows_land() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        pin_mock_provider();
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded detached run workspace");
        let caller = ready_caller(&seeded).await;
        let agent_uid = seed_agent(&seeded, caller.application_id, true, "Detached Agent").await;
        let query = format!(
            "mutation {{ runAgent(input: {{ agentUniversalIdentifier: \"{agent_uid}\", \
             prompt: \"say hi\", waitForCompletion: false }}) {{ {} }} }}",
            RUN_AGENT_RESULT_KEYS.join(" ")
        );

        let value = answer(&seeded, &caller.auth, query.as_str())
            .await
            .expect("runAgent answers without waiting");

        assert_eq!(value["status"], json!(RUN_STATUS_RUNNING));
        assert_eq!(value["success"], json!(true));
        assert!(value["result"].is_null(), "a detached answer has no result");
        assert!(value["error"].is_null());
        let thread_id = Uuid::parse_str(value["threadId"].as_str().unwrap_or_default())
            .expect("the detached answer carries its thread id");
        let run_id = Uuid::parse_str(value["runId"].as_str().unwrap_or_default())
            .expect("the detached answer carries its run id");
        let turn = turn_row(&seeded, run_id).await;
        assert_eq!(
            turn.status,
            turns::TURN_COMPLETED,
            "the port runs the loop inline, so the rows are already final while the answer says RUNNING"
        );
        assert_eq!(
            row_count(&seeded, turns::MESSAGE_TABLE).await,
            2,
            "the inline run lands the prompt and the reply for a detached answer"
        );
        assert_eq!(
            thread_ledger(&seeded, thread_id).await.title.as_deref(),
            Some("Detached Agent")
        );

        drop_workspace(&seeded).await;
    }
}
