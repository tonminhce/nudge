use std::sync::atomic::Ordering;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use super::{credits, errors, llm, stream, turns};
use crate::metadata::api::errors::GraphQlError;

pub const MAX_STEPS: usize = 300;
pub const AGENT_RUN_MAX_CONTINUATIONS: usize = 50;
pub const RUN_AGENT_MAX_WAIT_MS: i64 = 15 * 60 * 1_000;
pub const RUN_AGENT_SETTLED_RUN_TTL_SECONDS: u64 = 3_600;
pub const RUN_AGENT_SETTLED_RUN_RECONCILE_INTERVAL_MS: u64 = 10_000;
pub const STOP_REQUEST_TTL_SECONDS: u64 = 3_600;
pub const STREAM_RETRIES: usize = 2;
pub const AGENT_RUN_OUT_OF_CREDITS_ERROR: &str = "Agent stopped: no more available credits.";
pub const AGENT_RUN_STOPPED_ERROR: &str = "The run was stopped";
pub const AGENT_TURN_INTERRUPTED_ERROR: &str =
    "The response was interrupted before it could finish.";
pub const ASK_QUESTION_TOOL_NAME: &str = "ask_question";
pub const ASK_QUESTIONS_TOOL_NAME: &str = "ask_questions";
pub const PROPOSE_TOOL_CALL_TOOL_NAME: &str = "propose_tool_call";
pub const REQUEST_FORM_TOOL_NAME: &str = "request_form";
pub const WAIT_FOR_EVENT_TOOL_NAME: &str = "wait_for_event";
pub const WAIT_FOR_DURATION_TOOL_NAME: &str = "wait_for_duration";
pub const TOOL_STATUS_PENDING: &str = "pending";
pub const TOOL_STATUS_RUNNING: &str = "running";
pub const CHUNK_START: &str = "start";
pub const CHUNK_FINISH: &str = "finish";
pub const CHUNK_ABORT: &str = "abort";
pub const CHUNK_TEXT_DELTA: &str = "text-delta";
pub const CHUNK_REASONING_DELTA: &str = "reasoning-delta";
pub const CHUNK_MESSAGE_METADATA: &str = "message-metadata";
pub const PART_TYPES_SHOWN_TO_OTHERS: [&str; 1] = ["text"];
pub const PUBLIC_MESSAGE_METADATA_FIELDS: [&str; 3] = ["agentId", "isBuiltInAssistant", "turnId"];
pub const TURN_ERROR_STREAM_ERROR: &str = "STREAM_ERROR";
pub const TURN_ERROR_QUOTA_EXHAUSTED: &str = "QUOTA_EXHAUSTED";

pub fn pausing_tool_names() -> [&'static str; 4] {
    [
        ASK_QUESTION_TOOL_NAME,
        ASK_QUESTIONS_TOOL_NAME,
        PROPOSE_TOOL_CALL_TOOL_NAME,
        REQUEST_FORM_TOOL_NAME,
    ]
}

pub fn is_pausing_tool_name(name: &str) -> bool {
    pausing_tool_names().contains(&name)
}

pub fn read_tool_call_status(output: Option<&Value>) -> Option<&str> {
    output?
        .get("result")
        .and_then(Value::as_object)
        .and_then(|result| result.get("status"))
        .and_then(Value::as_str)
}

pub fn is_awaiting_pausing_tool_output(output: Option<&Value>) -> bool {
    read_tool_call_status(output) == Some(TOOL_STATUS_PENDING)
}

pub const ASK_QUESTION_PENDING_MESSAGE: &str =
    "Question presented to the user; awaiting their answer.";
pub const REQUEST_FORM_PENDING_MESSAGE: &str = "Form presented to the user; awaiting their answer.";
pub const PART_STATE_OUTPUT_AVAILABLE: &str = "output-available";

pub fn pending_pausing_output(tool_name: &str, input: &Value) -> Option<Value> {
    match tool_name {
        ASK_QUESTION_TOOL_NAME => Some(json!({
            "success": true,
            "message": ASK_QUESTION_PENDING_MESSAGE,
            "result": { "question": input, "status": TOOL_STATUS_PENDING },
        })),
        REQUEST_FORM_TOOL_NAME => Some(json!({
            "success": true,
            "message": REQUEST_FORM_PENDING_MESSAGE,
            "result": { "status": TOOL_STATUS_PENDING },
        })),
        _ => None,
    }
}

pub fn settle_paused_parts(parts: &mut [Value], awaiting: Option<&ToolCall>) -> usize {
    let Some(call) = awaiting else {
        return 0;
    };
    let Some(output) = pending_pausing_output(&call.tool_name, &call.input) else {
        return 0;
    };

    for part in parts.iter_mut() {
        if part.get("toolCallId").and_then(Value::as_str) == Some(call.tool_call_id.as_str()) {
            part["output"] = output;
            part["state"] = json!(PART_STATE_OUTPUT_AVAILABLE);

            return 1;
        }
    }

    0
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub tool_call_id: String,
    pub tool_name: String,
    pub input: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolOutcome {
    pub tool_call_id: String,
    pub tool_name: String,
    pub output: Value,
}

#[derive(Clone, Debug)]
pub struct StepRecord {
    pub usage: llm::TokenUsage,
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub outcomes: Vec<ToolOutcome>,
}

impl StepRecord {
    fn new() -> Self {
        Self {
            usage: llm::TokenUsage::zero(),
            text: String::new(),
            tool_calls: Vec::new(),
            outcomes: Vec::new(),
        }
    }
}

pub fn ends_on_pausing_tool_call(
    steps: &[StepRecord],
    offered_tool_names: Option<&[String]>,
) -> bool {
    let is_awaiting = |outcome: &ToolOutcome| match offered_tool_names {
        Some(names) => {
            names.contains(&outcome.tool_name)
                && is_awaiting_pausing_tool_output(Some(&outcome.output))
        }
        None => {
            is_pausing_tool_name(&outcome.tool_name)
                && is_awaiting_pausing_tool_output(Some(&outcome.output))
        }
    };

    steps
        .last()
        .map(|step| step.outcomes.iter().any(is_awaiting))
        .unwrap_or(false)
}

pub fn ends_without_a_tool_call(steps: &[StepRecord]) -> bool {
    steps.last().is_some_and(|step| step.tool_calls.is_empty())
}

pub fn stop_after_step(
    steps: &[StepRecord],
    stop_reason: Option<credits::StopReason>,
    offered_tool_names: Option<&[String]>,
    max_steps: usize,
    should_stop_after_step: Option<&(dyn Fn(&[StepRecord]) -> bool + Send + Sync)>,
) -> bool {
    stop_reason.is_some()
        || ends_on_pausing_tool_call(steps, offered_tool_names)
        || steps.len() >= max_steps
        || should_stop_after_step
            .map(|predicate| predicate(steps))
            .unwrap_or(false)
        || ends_without_a_tool_call(steps)
}

pub fn to_streamed_part_type(chunk_type: &str) -> String {
    for suffix in ["-start", "-delta", "-end"] {
        if let Some(base) = chunk_type.strip_suffix(suffix) {
            return base.to_string();
        }
    }

    chunk_type.to_string()
}

pub fn is_chunk_type_shown_to_others(chunk_type: &str) -> bool {
    matches!(chunk_type, CHUNK_START | CHUNK_FINISH | CHUNK_ABORT)
        || PART_TYPES_SHOWN_TO_OTHERS.contains(&to_streamed_part_type(chunk_type).as_str())
}

pub fn mask_stream_chunk_of_turn_acted_by_others(chunk: &Value) -> Value {
    let chunk_type = match chunk.get("type").and_then(Value::as_str) {
        Some(value) => value,
        None => return masked_metadata_chunk(),
    };

    if !is_chunk_type_shown_to_others(chunk_type) {
        return masked_metadata_chunk();
    }

    let mut visible = match chunk.as_object() {
        Some(map) => map.clone(),
        None => return masked_metadata_chunk(),
    };
    let metadata = visible.remove("messageMetadata");
    let public = match metadata.as_ref().and_then(Value::as_object) {
        Some(map) => {
            let entries = PUBLIC_MESSAGE_METADATA_FIELDS
                .iter()
                .filter_map(|key| map.get(*key).map(|value| (*key, value.clone())))
                .map(|(key, value)| (key.to_string(), value))
                .collect::<serde_json::Map<String, Value>>();

            Value::Object(entries)
        }
        None => Value::Null,
    };

    if public
        .as_object()
        .map(|map| !map.is_empty())
        .unwrap_or(false)
    {
        visible.insert("messageMetadata".to_string(), public);
    }

    Value::Object(visible)
}

fn masked_metadata_chunk() -> Value {
    json!({"type": CHUNK_MESSAGE_METADATA, "messageMetadata": {}})
}

pub fn turn_without_text_reason(
    is_aborted: bool,
    has_stream_error: bool,
    stop_reason: Option<credits::StopReason>,
) -> &'static str {
    if is_aborted {
        "user-cancelled"
    } else if has_stream_error {
        "stream-error"
    } else if stop_reason == Some(credits::StopReason::UserAllowance) {
        "user-credits-exhausted"
    } else if stop_reason == Some(credits::StopReason::WorkspaceAllowance) {
        "credits-exhausted"
    } else {
        "empty-completion"
    }
}

pub fn started_message_metadata(
    turn_id: Uuid,
    agent_id: Option<Uuid>,
    is_built_in_assistant: bool,
    at: DateTime<Utc>,
) -> Value {
    json!({
        "startedAt": at.to_rfc3339(),
        "turnId": turn_id.to_string(),
        "agentId": agent_id.map(|id| id.to_string()),
        "isBuiltInAssistant": is_built_in_assistant,
    })
}

pub fn finished_message_metadata(
    at: DateTime<Utc>,
    usage: &llm::TokenUsage,
    input_credits_micro: i64,
    output_credits_micro: i64,
    conversation_size: i64,
    context_window_tokens: Option<i64>,
) -> Value {
    json!({
        "createdAt": at.to_rfc3339(),
        "finishedAt": at.to_rfc3339(),
        "usage": {
            "inputTokens": usage.input_tokens,
            "outputTokens": usage.output_tokens,
            "cachedInputTokens": usage.cache_read_tokens,
            "inputCredits": credits::to_display_credits(input_credits_micro),
            "outputCredits": credits::to_display_credits(output_credits_micro),
            "conversationSize": conversation_size,
        },
        "model": {"contextWindowTokens": context_window_tokens},
    })
}

pub struct Billing<'a> {
    pub workspace_id: Uuid,
    pub user_workspace_id: Option<Uuid>,
    pub model_id: &'a str,
    pub operation_type: &'a str,
}

pub struct ChatSink {
    pub thread_id: Uuid,
    pub is_claimed: bool,
    pub workspace_member_id: Option<Uuid>,
}

pub struct TurnSink<'a> {
    pub schema: &'a str,
    pub turn_id: Uuid,
}

pub struct Loop<'a> {
    pub provider: &'a dyn llm::LlmProvider,
    pub redis: &'a redis::Client,
    pub pool: &'a PgPool,
    pub billing: Billing<'a>,
    pub request: llm::ProviderRequest,
    pub assistant_message_id: Uuid,
    pub chat: Option<ChatSink>,
    pub turn: Option<TurnSink<'a>>,
    pub agent_id: Option<Uuid>,
    pub is_built_in_assistant: bool,
    pub context_window_tokens: Option<i64>,
    pub offered_pausing_tool_names: Option<Vec<String>>,
    pub max_steps: usize,
    pub should_stop_after_step: Option<Arc<dyn Fn(&[StepRecord]) -> bool + Send + Sync>>,
}

#[derive(Debug)]
pub struct LoopOutcome {
    pub parts: Vec<Value>,
    pub text: String,
    pub steps: usize,
    pub usage: llm::TokenUsage,
    pub input_credits_micro: i64,
    pub output_credits_micro: i64,
    pub stop_reason: Option<credits::StopReason>,
    pub user_credits_used_micro: i64,
    pub is_paused: bool,
    pub awaiting: Option<ToolCall>,
    pub is_aborted: bool,
    pub stream_error: Option<GraphQlError>,
}

impl LoopOutcome {
    pub fn turn_error(&self) -> Option<Value> {
        if let Some(error) = self.stream_error.as_ref() {
            return Some(json!({
                "code": TURN_ERROR_STREAM_ERROR,
                "message": error.message,
            }));
        }

        self.stop_reason.map(|_| {
            json!({
                "code": TURN_ERROR_QUOTA_EXHAUSTED,
                "message": AGENT_RUN_OUT_OF_CREDITS_ERROR,
            })
        })
    }

    pub fn turn_status(&self) -> &'static str {
        if self.is_aborted {
            turns::TURN_CANCELLED
        } else if self.stream_error.is_some() || self.stop_reason.is_some() {
            turns::TURN_FAILED
        } else if self.is_paused {
            turns::TURN_WAITING_FOR_INPUT
        } else {
            turns::TURN_COMPLETED
        }
    }
}

fn text_part(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

fn reasoning_part(text: &str) -> Value {
    json!({"type": "reasoning", "text": text})
}

fn tool_part(call: &ToolCall, outcome: Option<&ToolOutcome>) -> Value {
    let mut part = json!({
        "type": format!("tool-{}", call.tool_name),
        "toolName": call.tool_name,
        "toolCallId": call.tool_call_id,
        "input": call.input,
        "state": if outcome.is_some() { "output-available" } else { "input-streaming" },
    });

    if let Some(resolved) = outcome {
        part["output"] = resolved.output.clone();
    }

    part
}

fn merge_or_push(parts: &mut Vec<Value>, part: Value) {
    let part_type = part.get("type").and_then(Value::as_str).unwrap_or("");

    if matches!(part_type, "text" | "reasoning") {
        if let Some(last) = parts.last_mut() {
            if last.get("type").and_then(Value::as_str) == Some(part_type) {
                let merged = format!(
                    "{}{}",
                    last.get("text").and_then(Value::as_str).unwrap_or(""),
                    part.get("text").and_then(Value::as_str).unwrap_or("")
                );

                last["text"] = json!(merged);

                return;
            }
        }
    }

    if let Some(call_id) = part.get("toolCallId").and_then(Value::as_str) {
        if let Some(existing) = parts
            .iter_mut()
            .find(|candidate| candidate.get("toolCallId").and_then(Value::as_str) == Some(call_id))
        {
            *existing = part;

            return;
        }
    }

    parts.push(part);
}

pub fn awaiting_call(
    steps: &[StepRecord],
    offered_tool_names: Option<&[String]>,
) -> Option<ToolCall> {
    let step = steps.last()?;

    step.tool_calls
        .iter()
        .find(|call| {
            let outcome = step
                .outcomes
                .iter()
                .find(|candidate| candidate.tool_call_id == call.tool_call_id);
            let is_offered = match offered_tool_names {
                Some(names) => names.contains(&call.tool_name),
                None => is_pausing_tool_name(&call.tool_name),
            };

            is_offered && is_awaiting_pausing_tool_output(outcome.map(|resolved| &resolved.output))
        })
        .cloned()
}

pub fn settle_turn(outcome: &LoopOutcome, is_paused: bool) -> (&'static str, Option<&'static str>) {
    if outcome.is_aborted {
        return ("FAILED", Some(AGENT_RUN_STOPPED_ERROR));
    }

    if outcome.stop_reason.is_none() && !is_paused {
        return ("COMPLETED", None);
    }

    ("FAILED", Some(AGENT_RUN_OUT_OF_CREDITS_ERROR))
}

pub fn continuation_limit_error() -> String {
    format!(
        "Agent stopped: it paused more than {} times in one run.",
        AGENT_RUN_MAX_CONTINUATIONS
    )
}

pub fn build_abort_error() -> GraphQlError {
    GraphQlError::new(AGENT_TURN_INTERRUPTED_ERROR, "STREAM_INTERRUPTED")
}

pub fn is_expected_loop_end(error: &GraphQlError) -> bool {
    error.code == "STREAM_INTERRUPTED" || error.message == AGENT_TURN_INTERRUPTED_ERROR
}

fn add_usage(total: &mut llm::TokenUsage, step: &llm::TokenUsage) {
    total.input_tokens += step.input_tokens;
    total.output_tokens += step.output_tokens;
    total.cache_read_tokens += step.cache_read_tokens;
    total.cache_write_tokens += step.cache_write_tokens;
    total.reasoning_tokens += step.reasoning_tokens;
}

pub fn split_credits_micro(
    model_id: &str,
    usage: &llm::TokenUsage,
) -> Result<(i64, i64), GraphQlError> {
    let model =
        credits::find_model_cost(model_id).ok_or_else(|| errors::unknown_model(model_id))?;
    let input = credits::convert_dollars_to_credits_micro(credits::cost_in_dollars(
        model,
        &llm::TokenUsage {
            input_tokens: usage.input_tokens,
            output_tokens: 0,
            cache_read_tokens: usage.cache_read_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            reasoning_tokens: 0,
        },
    ));
    let output = credits::convert_dollars_to_credits_micro(credits::cost_in_dollars(
        model,
        &llm::TokenUsage {
            input_tokens: 0,
            output_tokens: usage.output_tokens + usage.reasoning_tokens,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        },
    ));

    Ok((input, output))
}

async fn publish_chunk(loop_: &Loop<'_>, chunk: &Value) -> Result<(), GraphQlError> {
    let Some(sink) = loop_.chat.as_ref() else {
        return Ok(());
    };
    let event = json!({
        "type": "stream-chunk",
        "threadId": sink.thread_id.to_string(),
        "chunk": chunk,
    });

    stream::publish(
        loop_.redis,
        loop_.billing.workspace_id,
        sink.thread_id,
        &event,
        sink.is_claimed,
    )
    .await
}

impl Loop<'_> {
    pub async fn run(&self) -> Result<LoopOutcome, GraphQlError> {
        let mut steps: Vec<StepRecord> = Vec::new();
        let mut parts: Vec<Value> = Vec::new();
        let mut text = String::new();
        let mut usage = llm::TokenUsage::zero();
        let mut stop_reason: Option<credits::StopReason> = None;
        let mut user_credits_used_micro = 0_i64;
        let mut stream_error: Option<GraphQlError> = None;

        while stop_reason.is_none() && !self.request.is_aborted.load(Ordering::Relaxed) {
            let (record, step_parts, error) = self.read_step().await?;

            for part in step_parts {
                merge_or_push(&mut parts, part);
            }

            if !record.text.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }

                text.push_str(&record.text);
            }

            add_usage(&mut usage, &record.usage);
            let step_usage = record.usage.clone();
            steps.push(record);

            if let Some(error) = error {
                stream_error = Some(error);
                break;
            }

            let debit = credits::decrement_and_check_available_credits(
                self.redis,
                self.pool,
                self.billing.workspace_id,
                self.billing.user_workspace_id,
                self.billing.model_id,
                &step_usage,
            )
            .await?;

            if stop_reason.is_none() {
                stop_reason = debit.stop_reason;
            }

            user_credits_used_micro += debit.user_credits_used_micro;
            self.notify_user_credits_crossing(&debit).await;

            if stop_after_step(
                &steps,
                stop_reason,
                self.offered_pausing_tool_names.as_deref(),
                self.max_steps,
                self.should_stop_after_step.as_deref(),
            ) {
                break;
            }
        }

        let is_aborted = self.request.is_aborted.load(Ordering::Relaxed);
        let (input_credits_micro, output_credits_micro) =
            split_credits_micro(self.billing.model_id, &usage)?;

        if let Some(sink) = self.turn.as_ref() {
            turns::record_turn_usage(
                self.pool,
                sink.schema,
                sink.turn_id,
                self.chat.as_ref().map(|chat| chat.thread_id),
                usage.input_tokens,
                usage.output_tokens,
                usage.cache_read_tokens,
                usage.cache_write_tokens,
                input_credits_micro,
                output_credits_micro,
            )
            .await?;
        }

        if is_aborted {
            publish_chunk(self, &json!({"type": CHUNK_ABORT})).await?;
        } else {
            publish_chunk(
                self,
                &json!({
                    "type": CHUNK_FINISH,
                    "messageMetadata": finished_message_metadata(
                        Utc::now(),
                        &usage,
                        input_credits_micro,
                        output_credits_micro,
                        usage.input_tokens,
                        self.context_window_tokens,
                    ),
                }),
            )
            .await?;
        }

        let awaiting = awaiting_call(&steps, self.offered_pausing_tool_names.as_deref());
        let is_paused = awaiting.is_some() && stop_reason.is_none();

        if is_paused {
            settle_paused_parts(&mut parts, awaiting.as_ref());
        }

        Ok(LoopOutcome {
            parts,
            text,
            steps: steps.len(),
            usage,
            input_credits_micro,
            output_credits_micro,
            stop_reason,
            user_credits_used_micro,
            is_paused,
            awaiting,
            is_aborted,
            stream_error,
        })
    }

    async fn read_step(
        &self,
    ) -> Result<(StepRecord, Vec<Value>, Option<GraphQlError>), GraphQlError> {
        let mut receiver = self.provider.stream(self.request.clone()).await;
        let mut record = StepRecord::new();
        let mut text = String::new();
        let mut reasoning = String::new();
        let mut tool_names: Vec<(String, String)> = Vec::new();
        let mut stream_error: Option<GraphQlError> = None;
        let mut parts: Vec<Value> = Vec::new();
        let has_sink = self.chat.is_some();

        if has_sink {
            publish_chunk(
                self,
                &json!({"type": CHUNK_START, "messageId": self.assistant_message_id.to_string()}),
            )
            .await?;
            publish_chunk(
                self,
                &json!({
                    "type": CHUNK_MESSAGE_METADATA,
                    "messageMetadata": started_message_metadata(
                        self.turn.as_ref().map(|sink| sink.turn_id).unwrap_or_else(Uuid::nil),
                        self.agent_id,
                        self.is_built_in_assistant,
                        Utc::now(),
                    ),
                }),
            )
            .await?;
        }

        while let Some(event) = receiver.recv().await {
            match event {
                Ok(llm::ProviderEvent::TextDelta { text: delta }) => {
                    if text.is_empty() && has_sink {
                        publish_chunk(self, &json!({"type": "text-start"})).await?;
                    }

                    text.push_str(&delta);

                    if has_sink {
                        publish_chunk(self, &json!({"type": CHUNK_TEXT_DELTA, "text": delta}))
                            .await?;
                    }
                }
                Ok(llm::ProviderEvent::ReasoningDelta { text: delta }) => {
                    if reasoning.is_empty() && has_sink {
                        publish_chunk(self, &json!({"type": "reasoning-start"})).await?;
                    }

                    reasoning.push_str(&delta);

                    if has_sink {
                        publish_chunk(self, &json!({"type": CHUNK_REASONING_DELTA, "text": delta}))
                            .await?;
                    }
                }
                Ok(llm::ProviderEvent::ToolCall {
                    tool_call_id,
                    tool_name,
                    input,
                }) => {
                    record.tool_calls.push(ToolCall {
                        tool_call_id: tool_call_id.clone(),
                        tool_name: tool_name.clone(),
                        input: input.clone(),
                    });
                    tool_names.push((tool_call_id.clone(), tool_name.clone()));

                    if has_sink {
                        publish_chunk(
                            self,
                            &json!({
                                "type": format!("tool-{tool_name}"),
                                "toolCallId": tool_call_id,
                                "toolName": tool_name,
                                "input": input,
                            }),
                        )
                        .await?;
                    }
                }
                Ok(llm::ProviderEvent::Usage(step_usage)) => {
                    add_usage(&mut record.usage, &step_usage);
                }
                Err(error) => stream_error = Some(error),
            }
        }

        if has_sink {
            if !text.is_empty() {
                publish_chunk(self, &json!({"type": "text-end"})).await?;
            }

            if !reasoning.is_empty() {
                publish_chunk(self, &json!({"type": "reasoning-end"})).await?;
            }
        }

        record.text = text;
        record.outcomes = self.pending_outcomes(&tool_names);

        if !reasoning.is_empty() {
            parts.push(reasoning_part(&reasoning));
        }

        if !record.text.is_empty() {
            parts.push(text_part(&record.text));
        }

        for call in &record.tool_calls {
            let outcome = record
                .outcomes
                .iter()
                .find(|candidate| candidate.tool_call_id == call.tool_call_id);

            parts.push(tool_part(call, outcome));
        }

        Ok((record, parts, stream_error))
    }

    fn pending_outcomes(&self, calls: &[(String, String)]) -> Vec<ToolOutcome> {
        calls
            .iter()
            .filter(|(_, name)| self.is_offered_pausing_tool(name))
            .map(|(tool_call_id, tool_name)| ToolOutcome {
                tool_call_id: tool_call_id.clone(),
                tool_name: tool_name.clone(),
                output: json!({"result": {"status": TOOL_STATUS_PENDING}}),
            })
            .collect()
    }

    fn is_offered_pausing_tool(&self, name: &str) -> bool {
        match self.offered_pausing_tool_names.as_deref() {
            Some(names) => names.iter().any(|offered| offered == name),
            None => is_pausing_tool_name(name),
        }
    }

    async fn notify_user_credits_crossing(&self, debit: &credits::StepDebit) {
        let Some(sink) = self.chat.as_ref() else {
            return;
        };
        let (Some(member_id), Some(renews_at)) = (
            sink.workspace_member_id,
            debit.user_allowance_exhausted_until,
        ) else {
            return;
        };

        if debit.user_credits_used_micro <= 0 {
            return;
        }

        let event = json!({
            "type": "user-credits-exhausted",
            "workspaceMemberId": member_id.to_string(),
            "isFallingBackToWorkspaceCredits": debit.stop_reason.is_none(),
            "renewsAt": renews_at.to_rfc3339(),
        });
        let _ = stream::publish(
            self.redis,
            self.billing.workspace_id,
            sink.thread_id,
            &event,
            sink.is_claimed,
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, id: &str) -> ToolCall {
        ToolCall {
            tool_call_id: id.to_string(),
            tool_name: name.to_string(),
            input: json!({}),
        }
    }

    fn outcome(name: &str, id: &str, status: &str) -> ToolOutcome {
        ToolOutcome {
            tool_call_id: id.to_string(),
            tool_name: name.to_string(),
            output: json!({"result": {"status": status}}),
        }
    }

    fn step(outcomes: Vec<ToolOutcome>) -> StepRecord {
        StepRecord {
            usage: llm::TokenUsage::zero(),
            text: String::new(),
            tool_calls: outcomes
                .iter()
                .map(|item| call(&item.tool_name, &item.tool_call_id))
                .collect(),
            outcomes,
        }
    }

    #[test]
    fn the_pausing_tool_names_are_the_four_upstream_pausing_calls() {
        assert_eq!(
            pausing_tool_names(),
            [
                "ask_question",
                "ask_questions",
                "propose_tool_call",
                "request_form"
            ]
        );
        assert!(!is_pausing_tool_name(WAIT_FOR_EVENT_TOOL_NAME));
        assert!(is_pausing_tool_name(REQUEST_FORM_TOOL_NAME));
    }

    #[test]
    fn only_a_pending_result_counts_as_awaiting_output() {
        assert!(is_awaiting_pausing_tool_output(Some(
            &json!({"result": {"status": "pending"}})
        )));
        assert!(!is_awaiting_pausing_tool_output(Some(
            &json!({"result": {"status": "running"}})
        )));
        assert!(!is_awaiting_pausing_tool_output(Some(
            &json!({"status": "pending"})
        )));
        assert!(!is_awaiting_pausing_tool_output(None));
    }

    #[test]
    fn only_the_last_step_decides_whether_a_pausing_call_ended_the_loop() {
        let steps = vec![
            step(vec![outcome(
                ASK_QUESTION_TOOL_NAME,
                "a",
                TOOL_STATUS_PENDING,
            )]),
            step(vec![outcome(ASK_QUESTION_TOOL_NAME, "b", "completed")]),
        ];

        assert!(
            !ends_on_pausing_tool_call(&steps, None),
            "an awaiting call in an earlier step must not stop the loop"
        );
        assert!(ends_on_pausing_tool_call(&vec![steps[0].clone()], None));
        assert!(!ends_on_pausing_tool_call(&[], None));
    }

    #[test]
    fn an_offered_tool_name_list_overrides_the_pausing_tool_registry() {
        let offered = vec![step(vec![outcome(
            "custom_pause",
            "a",
            TOOL_STATUS_PENDING,
        )])];

        assert!(ends_on_pausing_tool_call(
            &offered,
            Some(&["custom_pause".to_string()])
        ));
        assert!(!ends_on_pausing_tool_call(&offered, None));

        let registered = vec![step(vec![outcome(
            ASK_QUESTION_TOOL_NAME,
            "b",
            TOOL_STATUS_PENDING,
        )])];

        assert!(
            !ends_on_pausing_tool_call(&registered, Some(&["custom_pause".to_string()])),
            "a registered pausing tool that is not offered no longer ends the step"
        );
    }

    #[test]
    fn the_stop_arms_match_the_reference_stop_when_predicate() {
        let steps = vec![step(vec![outcome("lookup_record", "s", "completed")])];

        assert!(!ends_without_a_tool_call(&steps));

        assert!(stop_after_step(
            &steps,
            Some(credits::StopReason::UserAllowance),
            None,
            300,
            None
        ));
        assert!(!stop_after_step(&steps, None, None, 300, None));
        assert!(stop_after_step(&steps, None, None, 1, None));
        assert!(stop_after_step(
            &steps,
            None,
            None,
            300,
            Some(&|_: &[StepRecord]| true)
        ));
        assert!(ends_on_pausing_tool_call(
            &vec![step(vec![outcome(
                REQUEST_FORM_TOOL_NAME,
                "r",
                TOOL_STATUS_PENDING
            )])],
            None
        ));

        let answered = vec![step(Vec::new())];
        assert!(
            ends_without_a_tool_call(&answered),
            "a step whose response carries no tool call is the sdk's own termination signal"
        );
        assert!(stop_after_step(&answered, None, None, 300, None));
        assert!(
            !ends_without_a_tool_call(&[]),
            "an empty trace never reports a finished answer"
        );
    }

    #[test]
    fn masking_replaces_hidden_parts_and_keeps_only_public_metadata() {
        let hidden = mask_stream_chunk_of_turn_acted_by_others(&json!({
            "type": "reasoning-delta",
            "text": "private chain of thought",
            "messageMetadata": {"turnId": "t", "usage": {"inputTokens": 4}}
        }));

        assert_eq!(hidden["type"], CHUNK_MESSAGE_METADATA);
        assert_eq!(hidden["messageMetadata"], json!({}));

        let visible = mask_stream_chunk_of_turn_acted_by_others(&json!({
            "type": CHUNK_TEXT_DELTA,
            "text": "hello",
            "messageMetadata": {"turnId": "t", "agentId": "a", "usage": {"inputTokens": 4}}
        }));

        assert_eq!(visible["type"], CHUNK_TEXT_DELTA);
        assert_eq!(visible["text"], "hello");
        assert!(visible["messageMetadata"].get("usage").is_none());
        assert_eq!(visible["messageMetadata"]["turnId"], "t");
        assert_eq!(visible["messageMetadata"]["agentId"], "a");
    }

    #[test]
    fn the_message_frame_chunks_survive_masking() {
        for chunk_type in [CHUNK_START, CHUNK_FINISH, CHUNK_ABORT] {
            let masked = mask_stream_chunk_of_turn_acted_by_others(&json!({"type": chunk_type}));

            assert_eq!(masked["type"], chunk_type);
        }
    }

    #[test]
    fn the_streamed_part_type_strips_the_framing_suffix() {
        assert_eq!(to_streamed_part_type("text-delta"), "text");
        assert_eq!(to_streamed_part_type("reasoning-start"), "reasoning");
        assert_eq!(
            to_streamed_part_type("tool-ask_question"),
            "tool-ask_question"
        );
    }

    #[test]
    fn the_turn_without_text_reasons_follow_the_reference_chain() {
        assert_eq!(turn_without_text_reason(true, true, None), "user-cancelled");
        assert_eq!(turn_without_text_reason(false, true, None), "stream-error");
        assert_eq!(
            turn_without_text_reason(false, false, Some(credits::StopReason::UserAllowance)),
            "user-credits-exhausted"
        );
        assert_eq!(
            turn_without_text_reason(false, false, Some(credits::StopReason::WorkspaceAllowance)),
            "credits-exhausted"
        );
        assert_eq!(
            turn_without_text_reason(false, false, None),
            "empty-completion"
        );
    }

    #[test]
    fn the_finish_metadata_uses_display_credits_and_the_cached_token_name() {
        let usage = llm::TokenUsage {
            input_tokens: 10,
            output_tokens: 4,
            cache_read_tokens: 2,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        };
        let at = DateTime::<Utc>::from_timestamp(1_700_000_000, 0).expect("instant");
        let value = finished_message_metadata(at, &usage, 2_000_000, 500_000, 10, Some(128_000));

        assert_eq!(value["createdAt"], value["finishedAt"]);
        assert_eq!(value["usage"]["cachedInputTokens"], 2);
        assert_eq!(value["usage"]["inputCredits"], 2.0);
        assert_eq!(value["usage"]["outputCredits"], 0.5);
        assert_eq!(value["model"]["contextWindowTokens"], 128_000);
    }

    #[test]
    fn a_credit_stop_fails_the_settled_run_even_when_the_turn_asked() {
        let outcome = LoopOutcome {
            parts: Vec::new(),
            text: String::new(),
            steps: 1,
            usage: llm::TokenUsage::zero(),
            input_credits_micro: 0,
            output_credits_micro: 0,
            stop_reason: Some(credits::StopReason::WorkspaceAllowance),
            user_credits_used_micro: 0,
            is_paused: true,
            awaiting: Some(call(ASK_QUESTION_TOOL_NAME, "a")),
            is_aborted: false,
            stream_error: None,
        };

        assert_eq!(
            settle_turn(&outcome, outcome.is_paused),
            ("FAILED", Some(AGENT_RUN_OUT_OF_CREDITS_ERROR))
        );
        assert_eq!(outcome.turn_status(), turns::TURN_FAILED);
        assert_eq!(
            outcome
                .turn_error()
                .expect("a quota outcome reports a turn error")["code"],
            TURN_ERROR_QUOTA_EXHAUSTED
        );

        let completed = LoopOutcome {
            stop_reason: None,
            is_paused: false,
            awaiting: None,
            parts: Vec::new(),
            text: String::new(),
            steps: 1,
            usage: llm::TokenUsage::zero(),
            input_credits_micro: 0,
            output_credits_micro: 0,
            user_credits_used_micro: 0,
            is_aborted: false,
            stream_error: None,
        };

        assert_eq!(settle_turn(&completed, false), ("COMPLETED", None));
        assert_eq!(completed.turn_status(), turns::TURN_COMPLETED);
        assert!(completed.turn_error().is_none());
    }

    #[test]
    fn an_aborted_run_reports_the_stopped_error_and_cancelled_turn_status() {
        let outcome = LoopOutcome {
            parts: Vec::new(),
            text: String::new(),
            steps: 1,
            usage: llm::TokenUsage::zero(),
            input_credits_micro: 0,
            output_credits_micro: 0,
            stop_reason: None,
            user_credits_used_micro: 0,
            is_paused: false,
            awaiting: None,
            is_aborted: true,
            stream_error: None,
        };

        assert_eq!(outcome.turn_status(), turns::TURN_CANCELLED);
        assert_eq!(
            settle_turn(&outcome, false),
            ("FAILED", Some(AGENT_RUN_STOPPED_ERROR))
        );
        assert!(is_expected_loop_end(&build_abort_error()));
        assert_eq!(
            continuation_limit_error(),
            "Agent stopped: it paused more than 50 times in one run."
        );
    }

    #[test]
    fn text_parts_merge_across_steps_and_tool_parts_keep_their_call_identity() {
        let mut parts = Vec::new();

        merge_or_push(&mut parts, text_part("one "));
        merge_or_push(&mut parts, text_part("two"));
        merge_or_push(
            &mut parts,
            tool_part(&call(ASK_QUESTION_TOOL_NAME, "q1"), None),
        );
        merge_or_push(
            &mut parts,
            tool_part(
                &call(ASK_QUESTION_TOOL_NAME, "q1"),
                Some(&outcome(ASK_QUESTION_TOOL_NAME, "q1", "completed")),
            ),
        );

        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0]["text"], "one two");
        assert_eq!(parts[1]["state"], "output-available");
        assert_eq!(parts[1]["toolCallId"], "q1");
        assert_eq!(parts[1]["output"]["result"]["status"], "completed");
    }

    #[test]
    fn the_awaiting_call_is_read_from_the_last_step_only() {
        let steps = vec![
            step(vec![outcome(
                ASK_QUESTION_TOOL_NAME,
                "old",
                TOOL_STATUS_PENDING,
            )]),
            step(Vec::new()),
        ];

        assert!(awaiting_call(&steps, None).is_none());
        assert!(awaiting_call(&[], None).is_none());
        assert_eq!(
            awaiting_call(&vec![steps[0].clone()], None).map(|item| item.tool_call_id),
            Some("old".to_string())
        );
    }

    #[test]
    fn a_stream_error_beats_the_credit_stop_in_the_turn_error_carrier() {
        let outcome = LoopOutcome {
            parts: Vec::new(),
            text: String::new(),
            steps: 1,
            usage: llm::TokenUsage::zero(),
            input_credits_micro: 0,
            output_credits_micro: 0,
            stop_reason: Some(credits::StopReason::UserAllowance),
            user_credits_used_micro: 0,
            is_paused: false,
            awaiting: None,
            is_aborted: false,
            stream_error: Some(GraphQlError::internal("provider answered 503")),
        };

        let error = outcome
            .turn_error()
            .expect("a stream error reports a turn error");

        assert_eq!(error["code"], TURN_ERROR_STREAM_ERROR);
        assert_eq!(error["message"], "provider answered 503");
    }

    #[test]
    fn the_input_and_output_credit_split_prices_only_its_own_side() {
        let model = "openai/gpt-4o-mini";
        let inputs = llm::TokenUsage {
            input_tokens: 1_000_000,
            ..llm::TokenUsage::zero()
        };
        let (input, output) = split_credits_micro(model, &inputs).expect("priced");

        assert_eq!(
            input, 150_000,
            "one million tokens at 0.15 dollars per million"
        );
        assert_eq!(output, 0, "no output tokens means no output credits");

        let written = llm::TokenUsage {
            output_tokens: 1_000_000,
            ..llm::TokenUsage::zero()
        };
        let (written_input, written_output) = split_credits_micro(model, &written).expect("priced");

        assert_eq!(written_input, 0);
        assert_eq!(
            written_output, 600_000,
            "one million tokens at 0.6 dollars per million"
        );

        let (reasoning_input, reasoning_output) = split_credits_micro(
            model,
            &llm::TokenUsage {
                input_tokens: 0,
                output_tokens: 0,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                reasoning_tokens: 1_000_000,
            },
        )
        .expect("priced");

        assert_eq!(reasoning_input, 0);
        assert_eq!(
            reasoning_output, written_output,
            "reasoning tokens are priced as output"
        );
    }

    #[tokio::test]
    async fn an_unpriced_model_fails_the_debit_before_the_loop_consumes_a_step() {
        let usage = llm::TokenUsage::zero();
        let error = split_credits_micro("openai/not-vendored", &usage)
            .err()
            .expect("the pricing seam rejects an unknown model");

        assert_eq!(error.code, "INTERNAL_SERVER_ERROR");
        assert_eq!(
            error.extensions["subCode"].as_str(),
            Some("API_KEY_NOT_CONFIGURED")
        );
    }
}
