use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use serde_json::{json, Map, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::secure_http::client::SecureHttpClient;
use crate::secure_http::error::OutboundRequestContext;
use crate::workflow::actions::action_type::{step_type_of, WorkflowActionType};
use crate::workflow::actions::error::{WorkflowStepExecutorError, WorkflowStepExecutorErrorCode};
use crate::workflow::actions::exec::{
    resolve_step_input, MCP_TOOL_INVALID_ARGUMENTS_MESSAGE, MCP_TOOL_REPORTED_ERROR_MESSAGE,
    MCP_TOOL_SERVER_INACTIVE_MESSAGE, MCP_TOOL_SERVER_NOT_FOUND_MESSAGE,
    MCP_TOOL_TOOL_NOT_FOUND_MESSAGE,
};

pub const MCP_PROTOCOL_VERSION: &str = "2025-06-18";
pub const MCP_CLIENT_NAME: &str = "nudge";
pub const MCP_CLIENT_VERSION: &str = "1.0.0";
pub const MCP_CALL_TIMEOUT_MS: u64 = 60_000;
pub const MCP_ACCEPT_HEADER: &str = "application/json, text/event-stream";
pub const MCP_SESSION_HEADER: &str = "mcp-session-id";

#[derive(Debug, Clone, PartialEq)]
pub struct McpToolPlan {
    pub mcp_server_id: String,
    pub tool_name: String,
    pub tool_input: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct McpServerTool {
    pub label: String,
    pub url: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum McpServerToolLookup {
    Found(Box<McpServerTool>),
    ServerNotFound,
    ServerInactive(String),
    ToolNotFound(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum McpToolCallOutcome {
    Succeeded { result: Value },
    Failed { error: String },
}

pub fn mcp_tool_plan(
    step: &Value,
    context: &Value,
) -> Result<McpToolPlan, WorkflowStepExecutorError> {
    if step_type_of(step) != Some(WorkflowActionType::McpTool) {
        return Err(WorkflowStepExecutorError::new(
            "Step is not an MCP tool action",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);

    Ok(McpToolPlan {
        mcp_server_id: input
            .get("mcpServerId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        tool_name: input
            .get("toolName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        tool_input: input.get("toolInput").cloned().unwrap_or(Value::Null),
    })
}

pub fn server_not_found_message(mcp_server_id: &str) -> String {
    MCP_TOOL_SERVER_NOT_FOUND_MESSAGE.replace("{id}", mcp_server_id)
}

pub fn server_inactive_message(label: &str) -> String {
    MCP_TOOL_SERVER_INACTIVE_MESSAGE.replace("{label}", label)
}

pub fn tool_not_found_message(label: &str, tool_name: &str) -> String {
    MCP_TOOL_TOOL_NOT_FOUND_MESSAGE
        .replace("{label}", label)
        .replace("{tool_name}", tool_name)
}

pub fn invalid_arguments_message(tool_name: &str) -> String {
    MCP_TOOL_INVALID_ARGUMENTS_MESSAGE.replace("{tool_name}", tool_name)
}

pub async fn find_server_tool(
    pool: &PgPool,
    workspace_id: Uuid,
    mcp_server_id: &str,
    tool_name: &str,
) -> Result<McpServerToolLookup, String> {
    let Ok(server_id) = Uuid::parse_str(mcp_server_id) else {
        return Ok(McpServerToolLookup::ServerNotFound);
    };

    let row: Option<(String, String, bool, Value)> = sqlx::query_as(
        "SELECT label, url, \"isActive\", tools FROM core.\"mcpServer\" \
         WHERE \"workspaceId\" = $1 AND id = $2 LIMIT 1",
    )
    .bind(workspace_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| error.to_string())?;

    let Some((label, url, is_active, tools)) = row else {
        return Ok(McpServerToolLookup::ServerNotFound);
    };

    if !is_active {
        return Ok(McpServerToolLookup::ServerInactive(label));
    }

    let tool = tools.as_array().and_then(|items| {
        items
            .iter()
            .find(|item| item.get("name").and_then(Value::as_str) == Some(tool_name))
            .cloned()
    });

    let Some(tool) = tool else {
        return Ok(McpServerToolLookup::ToolNotFound(label));
    };

    Ok(McpServerToolLookup::Found(Box::new(McpServerTool {
        label,
        url,
        input_schema: tool.get("inputSchema").cloned().unwrap_or(Value::Null),
    })))
}

pub fn remove_null_tool_arguments(value: &Value, schema: Option<&Value>) -> Value {
    let schema_node = schema.filter(|node| node.is_object());

    if let Some(items) = value.as_array() {
        let items_schema = schema_node.and_then(|node| node.get("items"));

        return Value::Array(
            items
                .iter()
                .map(|item| remove_null_tool_arguments(item, items_schema))
                .collect(),
        );
    }

    let Some(map) = value.as_object() else {
        return value.clone();
    };

    let properties = schema_node
        .and_then(|node| node.get("properties"))
        .and_then(Value::as_object);
    let required = schema_node
        .and_then(|node| node.get("required"))
        .and_then(Value::as_array);

    let mut cleaned = Map::new();

    for (key, entry) in map {
        if entry.is_null() {
            continue;
        }

        let cleaned_entry =
            remove_null_tool_arguments(entry, properties.and_then(|node| node.get(key)));

        if cleaned_entry
            .as_object()
            .is_some_and(|object| object.is_empty())
            && !required.is_some_and(|names| names.iter().any(|name| name.as_str() == Some(key)))
        {
            continue;
        }

        cleaned.insert(key.clone(), cleaned_entry);
    }

    Value::Object(cleaned)
}

pub fn from_call_tool_result(result: &Value) -> McpToolCallOutcome {
    if result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let text = result
            .get("content")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("text").and_then(Value::as_str))
                    .collect::<Vec<&str>>()
                    .join("\n")
            })
            .unwrap_or_default();

        let error = if text.is_empty() {
            MCP_TOOL_REPORTED_ERROR_MESSAGE.to_string()
        } else {
            text
        };

        return McpToolCallOutcome::Failed { error };
    }

    let result = match result.get("structuredContent") {
        Some(value) if !value.is_null() => value.clone(),
        _ => json!({ "content": content_items_without_binary_payload(result) }),
    };

    McpToolCallOutcome::Succeeded { result }
}

fn content_items_without_binary_payload(result: &Value) -> Vec<Value> {
    result
        .get("content")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let kind = item.get("type").and_then(Value::as_str)?;

                    let mut payload = Map::new();
                    payload.insert(String::from("type"), Value::String(kind.to_string()));

                    match kind {
                        "text" => {
                            payload.insert(
                                String::from("text"),
                                item.get("text").cloned().unwrap_or(Value::Null),
                            );
                        }
                        "image" | "audio" => {
                            payload.insert(
                                String::from("mimeType"),
                                item.get("mimeType").cloned().unwrap_or(Value::Null),
                            );
                        }
                        "resource" => {
                            let resource = item.get("resource");

                            payload.insert(
                                String::from("uri"),
                                resource
                                    .and_then(|resource| resource.get("uri"))
                                    .cloned()
                                    .unwrap_or(Value::Null),
                            );

                            if let Some(text) = resource.and_then(|resource| resource.get("text")) {
                                payload.insert(String::from("text"), text.clone());
                            }
                        }
                        "resource_link" => {
                            payload.insert(
                                String::from("uri"),
                                item.get("uri").cloned().unwrap_or(Value::Null),
                            );
                            payload.insert(
                                String::from("name"),
                                item.get("name").cloned().unwrap_or(Value::Null),
                            );
                        }
                        _ => return None,
                    }

                    Some(Value::Object(payload))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn call_tool(
    client: &SecureHttpClient,
    url: &str,
    tool_name: &str,
    tool_arguments: &Value,
    context: &OutboundRequestContext,
) -> Result<McpToolCallOutcome, String> {
    let session_id = initialize_session(client, url, context).await?;
    let (_, result) = request(
        client,
        url,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": tool_name, "arguments": tool_arguments },
        }),
        session_id.as_deref(),
        context,
    )
    .await?;

    match result.get("error") {
        Some(error) if !error.is_null() => {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("The MCP server reported an error")
                .to_string();

            Ok(McpToolCallOutcome::Failed { error: message })
        }
        _ => Ok(from_call_tool_result(
            result.get("result").unwrap_or(&Value::Null),
        )),
    }
}

async fn initialize_session(
    client: &SecureHttpClient,
    url: &str,
    context: &OutboundRequestContext,
) -> Result<Option<String>, String> {
    let (session_id, _) = request(
        client,
        url,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": MCP_CLIENT_NAME, "version": MCP_CLIENT_VERSION },
            },
        }),
        None,
        context,
    )
    .await?;

    if session_id.is_some() {
        let _ = request(
            client,
            url,
            &json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
            }),
            session_id.as_deref(),
            context,
        )
        .await;
    }

    Ok(session_id)
}

async fn request(
    client: &SecureHttpClient,
    url: &str,
    payload: &Value,
    session_id: Option<&str>,
    context: &OutboundRequestContext,
) -> Result<(Option<String>, Value), String> {
    let mut request = client
        .post(url)
        .header("accept", MCP_ACCEPT_HEADER)
        .timeout(Duration::from_millis(MCP_CALL_TIMEOUT_MS))
        .json(payload);

    if let Some(session_id) = session_id {
        request = request.header(MCP_SESSION_HEADER, session_id);
    }

    let response = request
        .send_with_context(context)
        .await
        .map_err(|error| error.to_string())?;

    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let answered_session_id = response
        .headers()
        .get(MCP_SESSION_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let body = response.text().await.map_err(|error| error.to_string())?;

    if !status.is_success() {
        return Err(format!("MCP server answered {status}"));
    }

    let message = parse_json_rpc_message(&body, &content_type).ok_or_else(|| {
        "The MCP server answered with a body that is not a JSON-RPC message".to_string()
    })?;

    Ok((answered_session_id, message))
}

fn parse_json_rpc_message(body: &str, content_type: &str) -> Option<Value> {
    if content_type.contains("text/event-stream") {
        return body
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .filter_map(|data| serde_json::from_str::<Value>(data.trim()).ok())
            .find(|message| message.get("result").is_some() || message.get("error").is_some());
    }

    serde_json::from_str::<Value>(body).ok()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::Mutex;

    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use crate::secure_http::client::SecureHttpClientConfig;
    use crate::secure_http::error::OutboundRequestSource;

    use super::*;

    #[test]
    fn null_tool_arguments_are_dropped_but_kept_when_the_schema_requires_them() {
        let value = json!({ "kept": "yes", "dropped": null, "nested": { "dropped": null } });
        let schema = json!({
            "type": "object",
            "properties": {
                "kept": { "type": "string" },
                "dropped": { "type": "string" },
                "nested": { "type": "object" },
            },
            "required": ["kept"],
        });

        assert_eq!(
            remove_null_tool_arguments(&value, Some(&schema)),
            json!({ "kept": "yes" })
        );

        let required = json!({
            "type": "object",
            "properties": { "dropped": { "type": "string" } },
            "required": ["dropped"],
        });

        assert_eq!(
            remove_null_tool_arguments(&json!({ "dropped": null }), Some(&required)),
            json!({})
        );
    }

    #[test]
    fn a_failed_tool_call_carries_the_reported_text() {
        let outcome = from_call_tool_result(
            &json!({ "isError": true, "content": [{ "type": "text", "text": "boom" }] }),
        );

        assert_eq!(
            outcome,
            McpToolCallOutcome::Failed {
                error: String::from("boom")
            }
        );
    }

    #[test]
    fn a_failed_tool_call_without_text_reports_the_server_error() {
        let outcome = from_call_tool_result(&json!({ "isError": true, "content": [] }));

        assert_eq!(
            outcome,
            McpToolCallOutcome::Failed {
                error: MCP_TOOL_REPORTED_ERROR_MESSAGE.to_string()
            }
        );
    }

    #[test]
    fn a_successful_tool_call_prefers_the_structured_content() {
        let outcome =
            from_call_tool_result(&json!({ "structuredContent": { "hits": 2 }, "content": [] }));

        assert_eq!(
            outcome,
            McpToolCallOutcome::Succeeded {
                result: json!({ "hits": 2 })
            }
        );
    }

    #[test]
    fn a_successful_tool_call_without_structured_content_keeps_the_content_items() {
        let outcome = from_call_tool_result(&json!({
            "content": [
                { "type": "text", "text": "hello" },
                { "type": "image", "mimeType": "image/png", "data": "binary" },
            ],
        }));

        assert_eq!(
            outcome,
            McpToolCallOutcome::Succeeded {
                result: json!({
                    "content": [
                        { "type": "text", "text": "hello" },
                        { "type": "image", "mimeType": "image/png" },
                    ],
                }),
            }
        );
    }

    #[test]
    fn a_server_event_stream_yields_the_json_rpc_message() {
        let body =
            "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"ok\":true}}\n\n";

        assert_eq!(
            parse_json_rpc_message(body, "text/event-stream"),
            Some(json!({ "jsonrpc": "2.0", "id": 2, "result": { "ok": true } }))
        );
    }

    #[test]
    fn a_json_body_yields_the_json_rpc_message() {
        let body = "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"ok\":true}}";

        assert_eq!(
            parse_json_rpc_message(body, "application/json"),
            Some(json!({ "jsonrpc": "2.0", "id": 2, "result": { "ok": true } }))
        );
    }

    async fn spawn_stub_mcp_server() -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("binding the stub mcp server");
        let address = listener.local_addr().expect("stub mcp address");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&seen);

        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let request = read_http_request(&mut socket).await;

                if let Ok(mut guard) = recorded.lock() {
                    guard.push(request.body.clone());
                }

                let method = serde_json::from_str::<Value>(&request.body)
                    .ok()
                    .and_then(|message| {
                        message
                            .get("method")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .unwrap_or_default();

                let response = match method.as_str() {
                    "initialize" => http_response(
                        200,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": 1,
                            "result": {
                                "protocolVersion": MCP_PROTOCOL_VERSION,
                                "capabilities": {},
                                "serverInfo": { "name": "stub", "version": "1.0.0" },
                            },
                        })
                        .to_string(),
                        Some("mcp-session-id: stub-session"),
                    ),
                    "tools/call" => http_response(
                        200,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": 2,
                            "result": {
                                "content": [{ "type": "text", "text": "found" }],
                                "structuredContent": { "hits": 2 },
                            },
                        })
                        .to_string(),
                        None,
                    ),
                    _ => http_response(202, "", None),
                };

                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });

        (format!("http://{address}/mcp"), seen)
    }

    struct StubRequest {
        body: String,
    }

    async fn read_http_request(socket: &mut tokio::net::TcpStream) -> StubRequest {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 1024];

        while let Ok(read) = socket.read(&mut chunk).await {
            if read == 0 {
                break;
            }

            buffer.extend_from_slice(&chunk[..read]);

            let Some(header_end) = String::from_utf8_lossy(&buffer)
                .find("\r\n\r\n")
                .map(|end| end + 4)
            else {
                continue;
            };

            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let content_length = headers
                .lines()
                .find(|line| line.to_ascii_lowercase().starts_with("content-length:"))
                .and_then(|line| line.split(':').nth(1))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);

            if buffer.len() - header_end >= content_length {
                break;
            }
        }

        let text = String::from_utf8_lossy(&buffer).to_string();
        let body = text
            .split_once("\r\n\r\n")
            .map(|(_, body)| body.to_string())
            .unwrap_or_default();

        StubRequest { body }
    }

    fn http_response(status: u16, body: &str, extra_header: Option<&str>) -> String {
        let mut response = format!(
            "HTTP/1.1 {status} OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
            body.len()
        );

        if let Some(extra_header) = extra_header {
            response.push_str(extra_header);
            response.push_str("\r\n");
        }

        response.push_str("\r\n");
        response.push_str(body);

        response
    }

    #[tokio::test]
    async fn a_call_reaches_the_mcp_tool_and_carries_its_result() {
        let (url, seen) = spawn_stub_mcp_server().await;
        let client = SecureHttpClient::new(
            crate::secure_http::policy::GuardPolicy::allow_all(),
            SecureHttpClientConfig {
                timeout: Duration::from_secs(5),
                connect_timeout: Duration::from_secs(2),
                respect_env_proxy: false,
                ..SecureHttpClientConfig::default()
            },
        )
        .expect("the mcp client");

        let outcome = call_tool(
            &client,
            &url,
            "search",
            &json!({ "query": "nudge" }),
            &OutboundRequestContext::new("workspace-1", OutboundRequestSource::McpServer),
        )
        .await
        .expect("the mcp call");

        assert_eq!(
            outcome,
            McpToolCallOutcome::Succeeded {
                result: json!({ "hits": 2 })
            }
        );

        let seen = seen.lock().expect("the recorded requests");
        assert!(
            seen.iter().any(|body| body.contains("\"initialize\"")),
            "the client must open the mcp session before calling the tool: {seen:?}"
        );
        assert!(
            seen.iter().any(|body| body.contains("\"tools/call\"")),
            "the client must call the named tool: {seen:?}"
        );
    }
}
