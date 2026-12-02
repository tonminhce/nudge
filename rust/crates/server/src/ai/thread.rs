use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::{format_timestamp, OperationContext};

use super::credits::to_display_credits;
use super::errors;

pub struct ChatThreadRow {
    pub id: Uuid,
    pub title: Option<String>,
    pub is_assistant_participant: bool,
    pub total_cache_read_tokens: i64,
    pub total_input_tokens: i64,
    pub total_output_tokens: i64,
    pub context_window_tokens: Option<i64>,
    pub conversation_size: i64,
    pub total_input_credits: i64,
    pub total_output_credits: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn chat_thread_json(row: &ChatThreadRow) -> Value {
    json!({
        "__typename": "AgentChatThread",
        "id": row.id.to_string(),
        "title": row.title.clone(),
        "isAssistantParticipant": row.is_assistant_participant,
        "totalCacheReadTokens": row.total_cache_read_tokens,
        "totalInputTokens": row.total_input_tokens,
        "totalOutputTokens": row.total_output_tokens,
        "contextWindowTokens": row.context_window_tokens,
        "conversationSize": row.conversation_size,
        "totalInputCredits": to_display_credits(row.total_input_credits),
        "totalOutputCredits": to_display_credits(row.total_output_credits),
        "createdAt": format_timestamp(row.created_at),
        "updatedAt": format_timestamp(row.updated_at),
        "deletedAt": row
            .deleted_at
            .map(|value| json!(format_timestamp(value)))
            .unwrap_or(Value::Null),
    })
}

fn parse_i64(text: Option<&str>) -> i64 {
    text.and_then(|value| value.trim().parse::<f64>().ok())
        .map(|value| value.round() as i64)
        .unwrap_or(0)
}

fn parse_opt_i64(text: Option<&str>) -> Option<i64> {
    text.and_then(|value| value.trim().parse::<f64>().ok())
        .map(|value| value.round() as i64)
}

fn row_error(error: sqlx::Error) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

fn argument_text<'a>(ctx: &'a OperationContext<'_>, name: &str) -> Option<&'a str> {
    ctx.selection
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .and_then(|(_, value)| value.as_str())
}

fn thread_select(schema: &str) -> String {
    format!(
        "SELECT t.id, t.title, t.\"isAssistantParticipant\", \
         t.\"totalCacheReadTokens\"::text AS total_cache_read_tokens, \
         t.\"totalInputTokens\"::text AS total_input_tokens, \
         t.\"totalOutputTokens\"::text AS total_output_tokens, \
         t.\"contextWindowTokens\"::text AS context_window_tokens, \
         t.\"conversationSize\"::text AS conversation_size, \
         t.\"totalInputCredits\"::text AS total_input_credits, \
         t.\"totalOutputCredits\"::text AS total_output_credits, \
         t.\"createdAt\" AS created_at, t.\"updatedAt\" AS updated_at, \
         t.\"deletedAt\" AS deleted_at \
         FROM \"{schema}\".\"agentChatThread\" t \
         WHERE t.id = $1",
    )
}

pub async fn load_thread(
    pool: &sqlx::PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<ChatThreadRow>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(thread_select(schema)))
        .bind(thread_id)
        .fetch_optional(pool)
        .await
        .map_err(row_error)?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some(ChatThreadRow {
        id: row.try_get::<Uuid, _>("id").map_err(row_error)?,
        title: row
            .try_get::<Option<String>, _>("title")
            .map_err(row_error)?,
        is_assistant_participant: row
            .try_get::<bool, _>("isAssistantParticipant")
            .map_err(row_error)?,
        total_cache_read_tokens: parse_i64(
            row.try_get::<Option<String>, _>("total_cache_read_tokens")
                .map_err(row_error)?
                .as_deref(),
        ),
        total_input_tokens: parse_i64(
            row.try_get::<Option<String>, _>("total_input_tokens")
                .map_err(row_error)?
                .as_deref(),
        ),
        total_output_tokens: parse_i64(
            row.try_get::<Option<String>, _>("total_output_tokens")
                .map_err(row_error)?
                .as_deref(),
        ),
        context_window_tokens: parse_opt_i64(
            row.try_get::<Option<String>, _>("context_window_tokens")
                .map_err(row_error)?
                .as_deref(),
        ),
        conversation_size: parse_i64(
            row.try_get::<Option<String>, _>("conversation_size")
                .map_err(row_error)?
                .as_deref(),
        ),
        total_input_credits: parse_i64(
            row.try_get::<Option<String>, _>("total_input_credits")
                .map_err(row_error)?
                .as_deref(),
        ),
        total_output_credits: parse_i64(
            row.try_get::<Option<String>, _>("total_output_credits")
                .map_err(row_error)?
                .as_deref(),
        ),
        created_at: row
            .try_get::<DateTime<Utc>, _>("created_at")
            .map_err(row_error)?,
        updated_at: row
            .try_get::<DateTime<Utc>, _>("updated_at")
            .map_err(row_error)?,
        deleted_at: row
            .try_get::<Option<DateTime<Utc>>, _>("deleted_at")
            .map_err(row_error)?,
    }))
}

pub async fn thread_json(
    pool: &sqlx::PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<Value>, GraphQlError> {
    let Some(row) = load_thread(pool, schema, thread_id).await? else {
        return Ok(None);
    };

    Ok(Some(chat_thread_json(&row)))
}

pub async fn chat_thread(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let raw_id = argument_text(ctx, "id")
        .ok_or_else(|| GraphQlError::validation("id argument must be a string"))?;
    let thread_id =
        Uuid::parse_str(raw_id).map_err(|_| GraphQlError::validation("id must be a valid UUID"))?;
    let caller_auth = ctx.auth.ok_or_else(errors::thread_not_found)?;
    let schema = nudge_core::ids::workspace_schema_name(&ctx.workspace_id);
    super::access::assert_thread_readable(ctx.state, caller_auth, thread_id).await?;

    thread_json(&ctx.state.core_pool, &schema, thread_id)
        .await?
        .ok_or_else(errors::thread_not_found)
}

#[cfg(test)]
mod tests {
    use super::{format_timestamp, parse_i64, parse_opt_i64, ChatThreadRow};
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    fn sample_row() -> ChatThreadRow {
        ChatThreadRow {
            id: Uuid::parse_str("5f3b3a2e-9d1c-4e8f-a2b1-6c7d8e9f0a1b").expect("valid uuid"),
            title: None,
            is_assistant_participant: true,
            total_cache_read_tokens: 12,
            total_input_tokens: 40,
            total_output_tokens: 60,
            context_window_tokens: None,
            conversation_size: 3,
            total_input_credits: 1_500_000,
            total_output_credits: 250_000,
            created_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
            updated_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
            deleted_at: None,
        }
    }

    #[test]
    fn a_soft_deleted_thread_answers_with_its_deleted_at() {
        let at = Utc.timestamp_opt(1_700_000_600, 0).unwrap();
        let row = ChatThreadRow {
            deleted_at: Some(at),
            ..sample_row()
        };
        let value = super::chat_thread_json(&row);

        assert_eq!(value["deletedAt"], format_timestamp(at));
    }

    #[test]
    fn dto_tags_the_agent_chat_thread_typename() {
        let value = super::chat_thread_json(&sample_row());
        assert_eq!(value["__typename"], "AgentChatThread");
    }

    #[test]
    fn dto_reports_credits_in_display_units() {
        let value = super::chat_thread_json(&sample_row());
        assert_eq!(value["totalInputCredits"], serde_json::json!(1.5));
        assert_eq!(value["totalOutputCredits"], serde_json::json!(0.25));
    }

    #[test]
    fn dto_keeps_nullable_fields_null() {
        let value = super::chat_thread_json(&sample_row());
        assert!(value["title"].is_null());
        assert!(value["contextWindowTokens"].is_null());
        assert!(value["deletedAt"].is_null());
    }

    #[test]
    fn dto_emits_tokens_as_whole_numbers() {
        let value = super::chat_thread_json(&sample_row());
        assert_eq!(value["totalCacheReadTokens"], 12);
        assert_eq!(value["totalInputTokens"], 40);
        assert_eq!(value["conversationSize"], 3);
    }

    #[test]
    fn numeric_text_parses_through_float_scale() {
        assert_eq!(parse_i64(Some("42")), 42);
        assert_eq!(parse_i64(Some("7.0")), 7);
        assert_eq!(parse_i64(None), 0);
        assert_eq!(parse_opt_i64(None), None);
        assert_eq!(parse_opt_i64(Some("2048")), Some(2048));
    }
}
