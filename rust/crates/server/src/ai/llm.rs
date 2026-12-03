use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use sha1::Digest;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;

use super::errors;

pub const AI_SDK_ANTHROPIC: &str = "@ai-sdk/anthropic";
pub const AI_SDK_OPENAI: &str = "@ai-sdk/openai";
pub const AI_SDK_AZURE: &str = "@ai-sdk/azure";
pub const AI_SDK_BEDROCK: &str = "@ai-sdk/amazon-bedrock";

pub const ENV_BASE_URL: &str = "NUDGE_AI_BASE_URL";
pub const ENV_API_KEY: &str = "NUDGE_AI_API_KEY";
pub const CHAT_COMPLETIONS_PATH: &str = "/chat/completions";
pub const HTTP_SUCCESS_STATUS: u16 = 200;
pub const HTTP_UNAUTHORIZED_STATUS: u16 = 401;
pub const HTTP_FORBIDDEN_STATUS: u16 = 403;
pub const HTTP_TOO_MANY_STATUS: u16 = 429;

#[derive(Clone, Debug, PartialEq)]
pub struct TokenUsage {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub reasoning_tokens: i64,
}

impl TokenUsage {
    pub fn zero() -> Self {
        Self {
            input_tokens: 0,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub provider_options: Option<Value>,
}

impl ChatMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            provider_options: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProviderRequest {
    pub model_id: String,
    pub sdk_package: String,
    pub system_prompt: String,
    pub context_messages: Vec<ChatMessage>,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolSpec>,
    pub tool_choice: &'static str,
    pub prompt_cache_key: Option<String>,
    pub is_aborted: Arc<AtomicBool>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProviderEvent {
    TextDelta {
        text: String,
    },
    ReasoningDelta {
        text: String,
    },
    ToolCall {
        tool_call_id: String,
        tool_name: String,
        input: Value,
    },
    Usage(TokenUsage),
}

pub type ProviderStream = mpsc::Receiver<Result<ProviderEvent, GraphQlError>>;

pub trait LlmProvider: Send + Sync {
    fn stream(
        &self,
        request: ProviderRequest,
    ) -> Pin<Box<dyn Future<Output = ProviderStream> + Send + '_>>;
}

pub fn supports_bedrock_cache_point(sdk_package: &str) -> bool {
    sdk_package == AI_SDK_BEDROCK
}

pub fn call_level_provider_options(
    sdk_package: &str,
    provider_options: Option<&Value>,
    prompt_cache_key: Option<&str>,
) -> Option<Value> {
    let existing = provider_options.cloned().unwrap_or_else(|| json!({}));

    match sdk_package {
        AI_SDK_ANTHROPIC => {
            let mut anthropic = existing
                .get("anthropic")
                .cloned()
                .unwrap_or_else(|| json!({}));
            anthropic["cacheControl"] = json!({"type": "ephemeral"});
            let mut merged = existing;
            merged["anthropic"] = anthropic;
            Some(merged)
        }
        AI_SDK_OPENAI => {
            let mut openai = existing.get("openai").cloned().unwrap_or_else(|| json!({}));
            openai["store"] = json!(false);
            if let Some(key) = prompt_cache_key {
                openai["promptCacheKey"] = json!(key);
            }
            let mut merged = existing;
            merged["openai"] = openai;
            Some(merged)
        }
        AI_SDK_AZURE => {
            let mut azure = existing.get("azure").cloned().unwrap_or_else(|| json!({}));
            azure["store"] = json!(false);
            let mut merged = existing;
            merged["azure"] = azure;
            Some(merged)
        }
        _ => provider_options.cloned(),
    }
}

/// The cache point lives on the last message only, so the prefix above it stays cacheable.
pub fn omit_bedrock_cache_point(provider_options: Option<&Value>) -> Option<Value> {
    let options = provider_options?;
    let mut merged = options.clone();

    if let Some(bedrock) = merged.get("bedrock").cloned() {
        let mut bedrock = bedrock;
        if let Some(object) = bedrock.as_object_mut() {
            object.remove("cachePoint");
            if object.is_empty() {
                merged.as_object_mut().map(|map| map.remove("bedrock"));
            } else {
                merged["bedrock"] = bedrock;
            }
        }
    }

    (merged.as_object().is_some_and(|map| !map.is_empty())).then_some(merged)
}

pub fn inject_cache_breakpoint(
    mut messages: Vec<ChatMessage>,
    sdk_package: &str,
) -> Result<Vec<ChatMessage>, GraphQlError> {
    if messages.is_empty() || !supports_bedrock_cache_point(sdk_package) {
        return Ok(messages);
    }

    let last = messages.len() - 1;
    for (index, message) in messages.iter_mut().enumerate() {
        let stripped = omit_bedrock_cache_point(message.provider_options.as_ref());
        message.provider_options = if index == last {
            let mut point = stripped.unwrap_or_else(|| json!({}));
            point["bedrock"] = json!({"cachePoint": {"type": "default"}});
            Some(point)
        } else {
            stripped
        };
    }

    Ok(messages)
}

pub fn wire_messages(request: &ProviderRequest) -> Result<Vec<Value>, GraphQlError> {
    let mut messages = vec![json!({"role": "system", "content": request.system_prompt})];
    let step_messages: Vec<ChatMessage> = request
        .context_messages
        .iter()
        .chain(request.messages.iter())
        .cloned()
        .collect();
    let breakpointed = inject_cache_breakpoint(step_messages, &request.sdk_package)?;

    for message in &breakpointed {
        messages.push(wire_message(message));
    }

    Ok(messages)
}

fn wire_message(message: &ChatMessage) -> Value {
    let mut wire = json!({"role": message.role, "content": message.content});

    if let Some(options) = &message.provider_options {
        wire["providerOptions"] = options.clone();
    }

    wire
}

pub fn wire_body(request: &ProviderRequest) -> Result<Value, GraphQlError> {
    let tools: Vec<Value> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.input_schema,
                },
            })
        })
        .collect();

    let mut body = json!({
        "model": request.model_id,
        "messages": wire_messages(request)?,
        "stream": true,
        "stream_options": {"include_usage": true},
    });

    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        body["tool_choice"] = json!(request.tool_choice);
    }

    if let Some(options) = call_level_provider_options(
        &request.sdk_package,
        None,
        request.prompt_cache_key.as_deref(),
    ) {
        body["providerOptions"] = options;
    }

    Ok(body)
}

pub fn parse_sse_event(raw: &str) -> Result<Vec<ProviderEvent>, GraphQlError> {
    let mut events = Vec::new();

    for line in raw.lines() {
        let Some(payload) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if payload == "[DONE]" || payload.is_empty() {
            continue;
        }

        let value: Value = serde_json::from_str(payload).map_err(|error| {
            errors::agent_execution_failed(
                format!("The provider sent an unreadable stream part: {error}"),
                None,
            )
        })?;

        if let Some(usage) = value.get("usage").filter(|usage| !usage.is_null()) {
            events.push(ProviderEvent::Usage(TokenUsage {
                input_tokens: usage
                    .get("prompt_tokens")
                    .and_then(Value::as_i64)
                    .or_else(|| usage.get("input_tokens").and_then(Value::as_i64))
                    .unwrap_or(0),
                output_tokens: usage
                    .get("completion_tokens")
                    .and_then(Value::as_i64)
                    .or_else(|| usage.get("output_tokens").and_then(Value::as_i64))
                    .unwrap_or(0),
                cache_read_tokens: usage
                    .pointer("/prompt_tokens_details/cached_tokens")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                cache_write_tokens: usage
                    .pointer("/prompt_tokens_details/cache_write_tokens")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
                reasoning_tokens: usage
                    .pointer("/completion_tokens_details/reasoning_tokens")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            }));
        }

        let Some(choice) = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| {
                choices
                    .iter()
                    .find(|choice| choice.get("delta").is_some() || choice.get("message").is_some())
            })
        else {
            continue;
        };

        let delta = choice
            .get("delta")
            .cloned()
            .or_else(|| choice.get("message").cloned())
            .unwrap_or_else(|| json!({}));

        if let Some(text) = delta.get("content").and_then(Value::as_str) {
            if !text.is_empty() {
                events.push(ProviderEvent::TextDelta {
                    text: text.to_string(),
                });
            }
        }

        if let Some(reasoning) = delta
            .get("reasoning_content")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
        {
            events.push(ProviderEvent::ReasoningDelta {
                text: reasoning.to_string(),
            });
        }

        for call in delta
            .get("tool_calls")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let Some(tool_name) = call
                .pointer("/function/name")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                continue;
            };
            let raw_arguments = call
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let input = if raw_arguments.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(raw_arguments).map_err(|error| {
                    errors::agent_execution_failed(
                        format!("The provider sent unreadable tool arguments: {error}"),
                        None,
                    )
                })?
            };

            events.push(ProviderEvent::ToolCall {
                tool_call_id: call
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()),
                tool_name,
                input,
            });
        }
    }

    Ok(events)
}

pub fn provider_error(status: u16, body: &str) -> GraphQlError {
    let detail = body.trim();
    let clipped = if detail.chars().count() > 400 {
        format!("{}…", detail.chars().take(400).collect::<String>())
    } else {
        detail.to_string()
    };

    match status {
        HTTP_UNAUTHORIZED_STATUS | HTTP_FORBIDDEN_STATUS => errors::agent_execution_failed(
            if clipped.is_empty() {
                "The AI provider rejected the configured key.".to_string()
            } else {
                format!("The AI provider rejected the configured key: {clipped}")
            },
            Some("The configured AI provider key was rejected."),
        ),
        HTTP_TOO_MANY_STATUS => errors::stream_interrupted(
            "The AI provider is rate limiting this workspace. Try again shortly.".to_string(),
        ),
        _ => errors::agent_execution_failed(
            format!("The AI provider answered {status}: {clipped}"),
            Some("Agent execution failed."),
        ),
    }
}

pub struct HttpProvider {
    pub base_url: String,
    pub api_key: String,
    pub client: reqwest::Client,
}

impl HttpProvider {
    pub fn from_env() -> Option<Self> {
        let base_url = std::env::var(ENV_BASE_URL)
            .ok()?
            .trim_end_matches('/')
            .to_string();
        let api_key = std::env::var(ENV_API_KEY).ok()?;

        Some(Self {
            base_url,
            api_key,
            client: reqwest::Client::new(),
        })
    }

    pub fn endpoint(&self) -> String {
        format!("{}{CHAT_COMPLETIONS_PATH}", self.base_url)
    }
}

impl LlmProvider for HttpProvider {
    fn stream(
        &self,
        request: ProviderRequest,
    ) -> Pin<Box<dyn Future<Output = ProviderStream> + Send + '_>> {
        Box::pin(async move {
            let (sender, receiver) = mpsc::channel(64);

            if request.is_aborted.load(Ordering::Acquire) {
                let _ = sender
                    .send(Err(errors::stream_interrupted(
                        "The response was interrupted before it could finish.",
                    )))
                    .await;
                return receiver;
            }

            let body = match wire_body(&request) {
                Ok(body) => body,
                Err(error) => {
                    let _ = sender.send(Err(error)).await;
                    return receiver;
                }
            };

            let response = self
                .client
                .post(self.endpoint())
                .bearer_auth(&self.api_key)
                .json(&body)
                .send()
                .await;

            let mut response = match response {
                Ok(response) => response,
                Err(error) => {
                    let _ = sender
                        .send(Err(errors::stream_interrupted(format!(
                            "The AI provider could not be reached: {error}"
                        ))))
                        .await;
                    return receiver;
                }
            };

            if response.status().as_u16() != HTTP_SUCCESS_STATUS {
                let status = response.status().as_u16();
                let text = response.text().await.unwrap_or_default();
                let _ = sender.send(Err(provider_error(status, &text))).await;
                return receiver;
            }

            let mut buffer = String::new();
            let mut failed = false;

            loop {
                let chunk = match response.chunk().await {
                    Ok(chunk) => chunk,
                    Err(error) => {
                        failed = true;
                        let _ = sender
                            .send(Err(errors::stream_interrupted(format!(
                                "The AI provider stream ended early: {error}"
                            ))))
                            .await;
                        break;
                    }
                };

                let Some(bytes) = chunk else {
                    break;
                };

                buffer.push_str(&String::from_utf8_lossy(&bytes));

                while let Some(split) = buffer.find("\n\n") {
                    let event = buffer[..split].to_string();
                    buffer.drain(..split + 2);

                    for parsed in parse_sse_buffer(&event) {
                        match parsed {
                            Ok(event) => {
                                if sender.send(Ok(event)).await.is_err() {
                                    return receiver;
                                }
                            }
                            Err(error) => {
                                let _ = sender.send(Err(error)).await;
                                return receiver;
                            }
                        }
                    }
                }

                if request.is_aborted.load(Ordering::Acquire) {
                    failed = true;
                    let _ = sender
                        .send(Err(errors::stream_interrupted(
                            "The response was interrupted before it could finish.",
                        )))
                        .await;
                    break;
                }
            }

            if !failed && !buffer.trim().is_empty() {
                for parsed in parse_sse_buffer(&buffer) {
                    match parsed {
                        Ok(event) => {
                            let _ = sender.send(Ok(event)).await;
                        }
                        Err(error) => {
                            let _ = sender.send(Err(error)).await;
                        }
                    }
                }
            }

            receiver
        })
    }
}

fn parse_sse_buffer(event: &str) -> Vec<Result<ProviderEvent, GraphQlError>> {
    let data = event
        .lines()
        .filter_map(|line| line.strip_prefix("data:").map(|rest| rest.trim()))
        .collect::<Vec<_>>()
        .join("");

    if data.is_empty() || data == "[DONE]" {
        return Vec::new();
    }

    match parse_sse_event(&format!("data: {data}")) {
        Ok(events) => events.into_iter().map(Ok).collect(),
        Err(error) => vec![Err(error)],
    }
}

#[derive(Default)]
pub struct MockProvider {
    steps: std::sync::Mutex<Vec<Vec<ProviderEvent>>>,
    pub fail_with: Option<GraphQlError>,
}

impl MockProvider {
    #[cfg(test)]
    pub fn scripted(steps: Vec<Vec<ProviderEvent>>) -> Self {
        Self {
            steps: std::sync::Mutex::new(steps),
            fail_with: None,
        }
    }

    #[cfg(test)]
    pub fn failing(error: GraphQlError) -> Self {
        Self {
            steps: std::sync::Mutex::new(Vec::new()),
            fail_with: Some(error),
        }
    }

    #[cfg(test)]
    pub fn remaining(&self) -> usize {
        self.steps
            .lock()
            .map(|steps| steps.len())
            .unwrap_or_default()
    }

    fn next_step(&self) -> Option<Vec<ProviderEvent>> {
        let mut steps = self.steps.lock().ok()?;
        if steps.is_empty() {
            None
        } else {
            Some(steps.remove(0))
        }
    }
}

impl LlmProvider for MockProvider {
    fn stream(
        &self,
        _request: ProviderRequest,
    ) -> Pin<Box<dyn Future<Output = ProviderStream> + Send + '_>> {
        Box::pin(async move {
            let (sender, receiver) = mpsc::channel(64);

            if let Some(error) = &self.fail_with {
                let _ = sender.send(Err(error.clone())).await;
                return receiver;
            }

            match self.next_step() {
                Some(events) => {
                    for event in events {
                        if sender.send(Ok(event)).await.is_err() {
                            break;
                        }
                    }
                }
                None => {
                    let _ = sender
                        .send(Ok(ProviderEvent::TextDelta {
                            text: "mock reply".to_string(),
                        }))
                        .await;
                    let _ = sender
                        .send(Ok(ProviderEvent::Usage(TokenUsage {
                            input_tokens: 10,
                            output_tokens: 5,
                            cache_read_tokens: 0,
                            cache_write_tokens: 0,
                            reasoning_tokens: 0,
                        })))
                        .await;
                }
            }

            receiver
        })
    }
}

pub fn provider_from_env() -> Arc<dyn LlmProvider> {
    match HttpProvider::from_env() {
        Some(provider) => Arc::new(provider),
        None => Arc::new(MockProvider::default()),
    }
}

pub const ENV_MODEL_IDS: &str = "NUDGE_AI_MODEL_IDS";
pub const ENV_DEFAULT_MODEL_ID: &str = "NUDGE_AI_DEFAULT_MODEL";
pub const ASSISTANT_MESSAGE_NAMESPACE: Uuid =
    Uuid::from_u128(0x0b9c_2a3d_4e5f_4a1b_8c2d_3e4f_5a6b_7c8d);

pub fn name_based_uuid(namespace: Uuid, name: &str) -> Uuid {
    let mut hasher = sha1::Sha1::new();

    hasher.update(namespace.as_bytes());
    hasher.update(name.as_bytes());

    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];

    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    Uuid::from_bytes(bytes)
}

pub fn assistant_message_id(stream_or_turn_key: &str) -> Uuid {
    name_based_uuid(ASSISTANT_MESSAGE_NAMESPACE, stream_or_turn_key)
}

pub fn configured_model_ids() -> Vec<String> {
    let mut seen = Vec::new();

    for entry in std::env::var(ENV_MODEL_IDS)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        if !seen.iter().any(|configured| configured == entry) {
            seen.push(entry.to_string());
        }
    }

    seen
}

fn registry_holds(configured: &[String], model_id: &str) -> bool {
    configured.iter().any(|entry| entry == model_id)
}

pub const WORKSPACE_DEFAULT_MODEL_ID: &str = "workspace-default-model";

pub fn resolve_model(requested: Option<&str>) -> Result<String, GraphQlError> {
    let configured = configured_model_ids();

    if configured.is_empty() {
        return Err(errors::api_key_not_configured());
    }

    let Some(model_id) =
        requested.filter(|value| !value.is_empty() && *value != WORKSPACE_DEFAULT_MODEL_ID)
    else {
        let fallback = std::env::var(ENV_DEFAULT_MODEL_ID)
            .unwrap_or_default()
            .trim()
            .to_string();

        return if registry_holds(&configured, &fallback) {
            Ok(fallback)
        } else {
            configured
                .first()
                .cloned()
                .ok_or_else(errors::api_key_not_configured)
        };
    };

    if registry_holds(&configured, model_id) {
        return Ok(model_id.to_string());
    }

    Err(errors::unknown_model(model_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(sdk_package: &str) -> ProviderRequest {
        ProviderRequest {
            model_id: "gpt-4o".to_string(),
            sdk_package: sdk_package.to_string(),
            system_prompt: "answer briefly".to_string(),
            context_messages: vec![],
            messages: vec![ChatMessage::new("user", "hi")],
            tools: vec![ToolSpec {
                name: "ask_user".to_string(),
                description: "ask a human".to_string(),
                input_schema: json!({"type": "object"}),
            }],
            tool_choice: "auto",
            prompt_cache_key: Some("ai-chat:thread-1".to_string()),
            is_aborted: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn the_openai_call_level_options_disable_storing_and_pin_the_cache_key() {
        let options = call_level_provider_options(AI_SDK_OPENAI, None, Some("k"))
            .expect("openai options built");
        assert_eq!(options["openai"]["store"], json!(false));
        assert_eq!(options["openai"]["promptCacheKey"], "k");
    }

    #[test]
    fn the_anthropic_call_level_options_carry_an_ephemeral_cache_control() {
        let options = call_level_provider_options(AI_SDK_ANTHROPIC, None, None)
            .expect("anthropic options built");
        assert_eq!(
            options["anthropic"]["cacheControl"],
            json!({"type": "ephemeral"})
        );
        assert!(options.get("openai").is_none());
    }

    #[test]
    fn the_azure_call_level_options_only_disable_storing() {
        let options = call_level_provider_options(AI_SDK_AZURE, None, Some("ignored"))
            .expect("azure options built");
        assert_eq!(options["azure"]["store"], json!(false));
        assert!(options["azure"].get("promptCacheKey").is_none());
    }

    #[test]
    fn an_unknown_package_keeps_the_caller_options_untouched() {
        let given = json!({"custom": {"a": 1}});
        let options = call_level_provider_options("@ai-sdk/xai", Some(&given), Some("k"))
            .expect("caller options kept");
        assert_eq!(options, given);
    }

    #[test]
    fn the_bedrock_cache_point_moves_to_the_last_message_only() {
        let messages = vec![
            ChatMessage {
                role: "system".to_string(),
                content: "a".to_string(),
                provider_options: Some(json!({"bedrock": {"cachePoint": {"type": "default"}}})),
            },
            ChatMessage {
                role: "user".to_string(),
                content: "b".to_string(),
                provider_options: None,
            },
        ];

        let with_point = inject_cache_breakpoint(messages, AI_SDK_BEDROCK).expect("injected");
        assert!(with_point[0]
            .provider_options
            .as_ref()
            .map(|options| options.get("bedrock").is_none())
            .unwrap_or(true));
        assert_eq!(
            with_point[1].provider_options,
            Some(json!({"bedrock": {"cachePoint": {"type": "default"}}}))
        );

        let unchanged = inject_cache_breakpoint(with_point, AI_SDK_OPENAI).expect("no injection");
        assert_eq!(
            unchanged[1].provider_options,
            Some(json!({"bedrock": {"cachePoint": {"type": "default"}}}))
        );
    }

    #[test]
    fn the_wire_body_streams_and_carries_the_system_message_first() {
        let body = wire_body(&request(AI_SDK_OPENAI)).expect("body built");
        assert_eq!(body["model"], "gpt-4o");
        assert_eq!(body["stream"], json!(true));
        assert_eq!(body["stream_options"]["include_usage"], json!(true));
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], "answer briefly");
        assert_eq!(body["messages"][1]["content"], "hi");
        assert_eq!(body["tools"][0]["function"]["name"], "ask_user");
        assert_eq!(body["tool_choice"], "auto");
        assert_eq!(
            body["providerOptions"]["openai"]["promptCacheKey"],
            "ai-chat:thread-1"
        );
    }

    #[test]
    fn a_tool_free_request_omits_the_tools_and_tool_choice() {
        let mut plain = request(AI_SDK_OPENAI);
        plain.tools.clear();
        let body = wire_body(&plain).expect("body built");
        assert!(body.get("tools").is_none());
        assert!(body.get("tool_choice").is_none());
    }

    #[test]
    fn a_bedrock_wire_body_puts_the_cache_point_on_the_last_step_message() {
        let mut bedrock = request(AI_SDK_BEDROCK);
        bedrock
            .context_messages
            .push(ChatMessage::new("user", "earlier"));
        let body = wire_body(&bedrock).expect("body built");
        assert_eq!(body["messages"][0]["role"], "system");
        assert!(body["messages"][0].get("providerOptions").is_none());
        assert!(body["messages"][1].get("providerOptions").is_none());
        assert_eq!(
            body["messages"][2]["providerOptions"]["bedrock"]["cachePoint"]["type"],
            "default"
        );
    }

    #[tokio::test]
    async fn a_stream_part_yields_text_then_tool_calls_then_usage() {
        let events = parse_sse_event(
            "data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\
             data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"call-9\",\"function\":{\"name\":\"ask_user\",\"arguments\":\"{\\\"q\\\":\\\"ok?\\\"}\"}}]}}]}\n\
             data: {\"usage\":{\"prompt_tokens\":11,\"completion_tokens\":7,\"prompt_tokens_details\":{\"cached_tokens\":4},\"completion_tokens_details\":{\"reasoning_tokens\":2}}}\n\
             data: [DONE]\n",
        )
        .expect("stream parsed");

        assert_eq!(
            events,
            vec![
                ProviderEvent::TextDelta {
                    text: "hel".to_string()
                },
                ProviderEvent::TextDelta {
                    text: "lo".to_string()
                },
                ProviderEvent::ToolCall {
                    tool_call_id: "call-9".to_string(),
                    tool_name: "ask_user".to_string(),
                    input: json!({"q": "ok?"}),
                },
                ProviderEvent::Usage(TokenUsage {
                    input_tokens: 11,
                    output_tokens: 7,
                    cache_read_tokens: 4,
                    cache_write_tokens: 0,
                    reasoning_tokens: 2,
                }),
            ]
        );
    }

    #[test]
    fn unreadable_stream_json_is_an_execution_failure_not_a_silent_stop() {
        let error =
            parse_sse_event("data: {not json").expect_err("the parser rejects unreadable parts");
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::AGENT_EXECUTION_FAILED)
        );
        assert_eq!(error.code, "INTERNAL_SERVER_ERROR");
    }

    #[test]
    fn a_rejected_key_surfaces_as_an_execution_failure_naming_the_key() {
        let error = provider_error(
            HTTP_UNAUTHORIZED_STATUS,
            "{\"error\":{\"message\":\"Incorrect API key\"}}",
        );
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::AGENT_EXECUTION_FAILED)
        );
        assert_eq!(error.code, "INTERNAL_SERVER_ERROR");
        assert!(error.message.contains("rejected the configured key"));
        assert_eq!(
            error
                .extensions
                .get("userFriendlyMessage")
                .and_then(Value::as_str),
            Some("The configured AI provider key was rejected.")
        );
    }

    #[test]
    fn a_rate_limit_is_a_interrupted_stream_the_client_can_retry() {
        let error = provider_error(HTTP_TOO_MANY_STATUS, "slow down");
        assert_eq!(errors::ai_code(&error), Some(errors::STREAM_INTERRUPTED));
        assert!(error.message.contains("rate limiting"));
    }

    #[tokio::test]
    async fn the_mock_driver_answers_from_its_script_then_runs_out() {
        let provider = MockProvider::scripted(vec![vec![ProviderEvent::TextDelta {
            text: "first".to_string(),
        }]]);
        assert_eq!(provider.remaining(), 1);

        let mut stream = LlmProvider::stream(&provider, request(AI_SDK_OPENAI)).await;
        let first = tokio::time::timeout(std::time::Duration::from_secs(2), stream.recv())
            .await
            .expect("scripted event")
            .expect("event sent")
            .expect("no error");
        assert!(matches!(
            first,
            ProviderEvent::TextDelta { ref text } if text == "first"
        ));
        assert_eq!(provider.remaining(), 0);
    }

    #[tokio::test]
    async fn the_mock_failure_driver_returns_the_injected_contract_error() {
        let provider = MockProvider::failing(errors::model_disabled());
        let mut stream = LlmProvider::stream(&provider, request(AI_SDK_OPENAI)).await;
        let received = tokio::time::timeout(std::time::Duration::from_secs(2), stream.recv())
            .await
            .expect("failure delivered")
            .expect("channel alive");
        let error = received.expect_err("the driver failed the step");
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::AGENT_EXECUTION_FAILED)
        );
        assert_eq!(error.message, errors::MODEL_DISABLED_MESSAGE);
    }

    #[test]
    fn the_agent_default_model_id_auto_selects_the_workspace_model() {
        std::env::set_var(ENV_MODEL_IDS, "openai/gpt-4o-mini");
        std::env::set_var(ENV_DEFAULT_MODEL_ID, "openai/gpt-4o-mini");

        assert_eq!(
            resolve_model(Some(WORKSPACE_DEFAULT_MODEL_ID)).expect("the sentinel auto-selects"),
            "openai/gpt-4o-mini"
        );
    }

    #[test]
    fn a_model_outside_the_registry_answers_the_registry_message_with_its_id() {
        std::env::set_var(ENV_MODEL_IDS, "openai/gpt-4o-mini");
        let error = resolve_model(Some("anthropic/claude-opus-9"))
            .expect_err("an unconfigured model is refused");

        assert_eq!(
            errors::ai_code(&error),
            Some(errors::API_KEY_NOT_CONFIGURED)
        );
        assert_eq!(
            error.message,
            "Model anthropic/claude-opus-9 not found in registry. Check that the corresponding AI provider is configured."
        );
    }
}
