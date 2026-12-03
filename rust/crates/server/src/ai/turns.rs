use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;

pub const ROLE_SYSTEM: &str = "system";
pub const ROLE_USER: &str = "user";
pub const ROLE_ASSISTANT: &str = "assistant";

pub const MESSAGE_QUEUED: &str = "queued";
pub const MESSAGE_SENT: &str = "sent";

pub const TURN_RUNNING: &str = "running";
pub const TURN_WAITING_FOR_INPUT: &str = "waiting_for_input";
pub const TURN_COMPLETED: &str = "completed";
pub const TURN_CANCELLED: &str = "cancelled";
pub const TURN_FAILED: &str = "failed";

pub const CONVERSATION_STANDARD: &str = "STANDARD";
pub const CONVERSATION_DIRECT_MESSAGE: &str = "DIRECT_MESSAGE";

pub const THREAD_TABLE: &str = "agentChatThread";
pub const MESSAGE_TABLE: &str = "agentMessage";
pub const PART_TABLE: &str = "agentMessagePart";
pub const TURN_TABLE: &str = "agentTurn";
pub const PARTICIPANT_TABLE: &str = "agentChatThreadParticipant";
pub const RECORD_SHARE_TABLE: &str = "recordShare";
pub const ASSISTANT_MODE_NEVER: &str = "NEVER";
pub const ASSISTANT_MODE_MENTION_ONLY: &str = "MENTION_ONLY";
pub const ASSISTANT_MODE_AUTOMATIC: &str = "AUTOMATIC";
pub const LAST_MESSAGE_TEXT_MAX_LENGTH: usize = 280;

pub fn is_final_turn_status(status: &str) -> bool {
    matches!(status, TURN_COMPLETED | TURN_CANCELLED | TURN_FAILED)
}

fn internal(error: impl std::fmt::Display) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

pub fn direct_message_pair(first: Uuid, second: Uuid) -> (Uuid, Uuid) {
    let first_text = first.hyphenated().to_string();
    let second_text = second.hyphenated().to_string();

    if first_text <= second_text {
        (first, second)
    } else {
        (second, first)
    }
}

pub async fn create_thread(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    workspace_member_id: Uuid,
    title: Option<&str>,
    channel_id: Option<Uuid>,
) -> Result<(), GraphQlError> {
    let (channel_clause, channel_value) = if channel_id.is_some() {
        (", \"channelId\"", ", $4")
    } else {
        ("", "")
    };
    let mut query = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{THREAD_TABLE}\" (id, \"workspaceMemberId\", title{channel_clause}) \
         VALUES ($1, $2, $3{channel_value})"
    )))
    .bind(thread_id)
    .bind(workspace_member_id)
    .bind(title);

    if let Some(channel_id) = channel_id {
        query = query.bind(channel_id);
    }

    query.execute(pool).await.map_err(internal)?;
    Ok(())
}

pub async fn create_direct_message_thread(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    workspace_member_id: Uuid,
    first: Uuid,
    second: Uuid,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{THREAD_TABLE}\" \
         (id, \"workspaceMemberId\", \"conversationType\", \
          \"directMessageFirstWorkspaceMemberId\", \"directMessageSecondWorkspaceMemberId\", \
          \"isAssistantParticipant\", \"_isPrivate\") \
         VALUES ($1, $2, $3::\"{schema}\".\"agentChatThread_conversationType_enum\", $4, $5, FALSE, TRUE) \
         ON CONFLICT DO NOTHING"
    )))
    .bind(thread_id)
    .bind(workspace_member_id)
    .bind(CONVERSATION_DIRECT_MESSAGE)
    .bind(first)
    .bind(second)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub async fn mark_thread_private(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \"_isPrivate\" = TRUE WHERE id = $1"
    )))
    .bind(thread_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn replace_owner_share(
    pool: &PgPool,
    schema: &str,
    object_metadata_id: Uuid,
    thread_id: Uuid,
    workspace_member_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM \"{schema}\".\"recordShare\" \
         WHERE \"recordId\" = $1 AND \"objectMetadataId\" = $2 AND \"principalId\" = $3"
    )))
    .bind(thread_id)
    .bind(object_metadata_id)
    .bind(workspace_member_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"recordShare\" \
         (\"recordId\", \"objectMetadataId\", \"principalId\", \"principalType\", \
          \"accessLevel\", \"rowCause\", \"sourceId\") \
         VALUES ($1, $2, $3, 'WORKSPACE_MEMBER'::\"{schema}\".\"recordShare_principalType_enum\", \
                 'FULL'::\"{schema}\".\"recordShare_accessLevel_enum\", \
                 'OWNER'::\"{schema}\".\"recordShare_rowCause_enum\", $1)"
    )))
    .bind(thread_id)
    .bind(object_metadata_id)
    .bind(workspace_member_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn find_direct_message_thread(
    pool: &PgPool,
    schema: &str,
    first: Uuid,
    second: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{THREAD_TABLE}\" \
         WHERE \"directMessageFirstWorkspaceMemberId\" = $1 \
           AND \"directMessageSecondWorkspaceMemberId\" = $2 \
         ORDER BY \"createdAt\" ASC LIMIT 1"
    )))
    .bind(first)
    .bind(second)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.map(|(id,)| id))
}

pub struct ThreadHead {
    pub active_stream_id: Option<String>,
    pub pending_question_message_id: Option<Uuid>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub conversation_type: String,
    pub workspace_member_id: Option<Uuid>,
    pub channel_id: Option<Uuid>,
    pub is_assistant_participant: bool,
    pub context_window_tokens: Option<i64>,
}

pub async fn read_thread_head(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<ThreadHead>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"activeStreamId\", \"pendingQuestionMessageId\", \"deletedAt\", \
                \"conversationType\"::text AS conversation_type, \
                \"workspaceMemberId\", \"channelId\", \"isAssistantParticipant\", \
                \"contextWindowTokens\"::text AS context_window_tokens \
         FROM \"{schema}\".\"{THREAD_TABLE}\" WHERE id = $1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some(ThreadHead {
        active_stream_id: row
            .try_get::<Option<String>, _>("activeStreamId")
            .map_err(internal)?,
        pending_question_message_id: row
            .try_get::<Option<Uuid>, _>("pendingQuestionMessageId")
            .map_err(internal)?,
        deleted_at: row
            .try_get::<Option<DateTime<Utc>>, _>("deletedAt")
            .map_err(internal)?,
        conversation_type: row
            .try_get::<String, _>("conversation_type")
            .map_err(internal)?,
        workspace_member_id: row
            .try_get::<Option<Uuid>, _>("workspaceMemberId")
            .map_err(internal)?,
        channel_id: row
            .try_get::<Option<Uuid>, _>("channelId")
            .map_err(internal)?,
        is_assistant_participant: row
            .try_get::<bool, _>("isAssistantParticipant")
            .map_err(internal)?,
        context_window_tokens: row
            .try_get::<Option<String>, _>("context_window_tokens")
            .map_err(internal)?
            .and_then(|value| value.trim().parse::<f64>().ok())
            .map(|value| value.round() as i64),
    }))
}

pub async fn direct_message_pair_of(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<(Option<Uuid>, Option<Uuid>), GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"directMessageFirstWorkspaceMemberId\", \"directMessageSecondWorkspaceMemberId\" \
         FROM \"{schema}\".\"{THREAD_TABLE}\" WHERE id = $1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok((None, None));
    };

    Ok((
        row.try_get::<Option<Uuid>, _>("directMessageFirstWorkspaceMemberId")
            .map_err(internal)?,
        row.try_get::<Option<Uuid>, _>("directMessageSecondWorkspaceMemberId")
            .map_err(internal)?,
    ))
}

pub async fn turn_status(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
) -> Result<Option<String>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"status\" FROM \"{schema}\".\"{TURN_TABLE}\" WHERE id = $1"
    )))
    .bind(turn_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    row.map(|row| row.try_get::<String, _>("status").map_err(internal))
        .transpose()
}

pub async fn turn_user_message_id(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"turnId\" = $1 AND role = 'user' ORDER BY \"createdAt\" ASC LIMIT 1"
    )))
    .bind(turn_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    Ok(row.map(|(message_id,)| message_id))
}

pub async fn restore_thread(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \"deletedAt\" = NULL, \"updatedAt\" = now() WHERE id = $1"
    )))
    .bind(thread_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn stamp_first_activity(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \"lastActivityAt\" = now(), \"updatedAt\" = now() \
         WHERE id = $1 AND \"lastActivityAt\" IS NULL"
    )))
    .bind(thread_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub async fn record_message_activity(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    workspace_member_id: Option<Uuid>,
    text: &str,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" \
         SET \"lastActivityAt\" = now(), \
             \"lastMessageText\" = left(NULLIF(btrim($2), ''), {LAST_MESSAGE_TEXT_MAX_LENGTH}), \
             \"lastMessageSenderWorkspaceMemberId\" = $3, \"updatedAt\" = now() \
         WHERE id = $1"
    )))
    .bind(thread_id)
    .bind(text)
    .bind(workspace_member_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn mark_participant_read(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    workspace_member_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{PARTICIPANT_TABLE}\" \
         (\"threadId\", \"workspaceMemberId\", \"lastReadAt\", \"isSubscribed\", \"_isPrivate\") \
         VALUES ($1, $2, now(), TRUE, TRUE) \
         ON CONFLICT DO NOTHING"
    )))
    .bind(thread_id)
    .bind(workspace_member_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnActor {
    pub workspace_member_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
}

impl TurnActor {
    pub fn member(workspace_member_id: Uuid) -> Self {
        Self {
            workspace_member_id: Some(workspace_member_id),
            application_id: None,
        }
    }
}

pub async fn insert_turn(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
    thread_id: Option<Uuid>,
    status: &str,
    model_id: Option<&str>,
    actor: TurnActor,
) -> Result<(), GraphQlError> {
    let context = actor
        .application_id
        .map(|application_id| serde_json::json!({ "applicationId": application_id.to_string() }));
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{TURN_TABLE}\" \
         (id, \"threadId\", status, \"startedAt\", \"endedAt\", \"modelId\", \
          \"createdByWorkspaceMemberId\", \"createdByContext\") \
         VALUES ($1, $2, $3, now(), $4, $5, $6, $7::jsonb)"
    )))
    .bind(turn_id)
    .bind(thread_id)
    .bind(status)
    .bind(if is_final_turn_status(status) {
        Some(Utc::now())
    } else {
        None
    })
    .bind(model_id)
    .bind(actor.workspace_member_id)
    .bind(context)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn latest_turn_opened_by(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<(Option<Uuid>, Option<Uuid>)>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"createdByWorkspaceMemberId\", \"createdByContext\" \
         FROM \"{schema}\".\"{TURN_TABLE}\" \
         WHERE \"threadId\" = $1 AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\" DESC, \"id\" DESC LIMIT 1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    let workspace_member_id = row
        .try_get::<Option<Uuid>, _>("createdByWorkspaceMemberId")
        .map_err(internal)?;
    let application_id = row
        .try_get::<Option<Value>, _>("createdByContext")
        .map_err(internal)?
        .and_then(|context| {
            context
                .get("applicationId")
                .and_then(Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok())
        });

    Ok(Some((workspace_member_id, application_id)))
}

pub async fn mark_turn_running(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
    claimed_stream_id: &str,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{TURN_TABLE}\" \
         SET status = $2, \"startedAt\" = COALESCE(\"startedAt\", now()), \"endedAt\" = NULL, \
             error = NULL, \"updatedAt\" = now() \
         WHERE id = $1 \
           AND EXISTS (SELECT 1 FROM \"{schema}\".\"{THREAD_TABLE}\" \
                       WHERE id = \"threadId\" AND \"activeStreamId\" = $3)"
    )))
    .bind(turn_id)
    .bind(TURN_RUNNING)
    .bind(claimed_stream_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub async fn finish_turn(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
    status: &str,
    error: Option<&Value>,
    model_id: Option<&str>,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{TURN_TABLE}\" \
         SET status = $2, error = $3::jsonb, \"endedAt\" = $4, \
             \"modelId\" = COALESCE($5, \"modelId\"), \"updatedAt\" = now() \
         WHERE id = $1"
    )))
    .bind(turn_id)
    .bind(status)
    .bind(error)
    .bind(if is_final_turn_status(status) {
        Some(Utc::now())
    } else {
        None
    })
    .bind(model_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

#[allow(clippy::too_many_arguments)]
pub async fn record_turn_usage(
    pool: &PgPool,
    schema: &str,
    turn_id: Uuid,
    thread_id: Option<Uuid>,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_creation_tokens: i64,
    input_credits_micro: i64,
    output_credits_micro: i64,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH step AS (SELECT $3::double precision AS input_tokens, $4::double precision AS output_tokens, \
                              $5::numeric AS cache_read, $6::numeric AS cache_write, \
                              $7::numeric AS input_credits, $8::numeric AS output_credits) \
         UPDATE \"{schema}\".\"{TURN_TABLE}\" t \
         SET \"inputTokens\" = COALESCE(t.\"inputTokens\", 0) + step.input_tokens, \
             \"outputTokens\" = COALESCE(t.\"outputTokens\", 0) + step.output_tokens, \
             \"cacheReadTokens\" = COALESCE(t.\"cacheReadTokens\", 0) + step.cache_read, \
             \"cacheCreationTokens\" = COALESCE(t.\"cacheCreationTokens\", 0) + step.cache_write, \
             \"inputCredits\" = COALESCE(t.\"inputCredits\", 0) + step.input_credits, \
             \"outputCredits\" = COALESCE(t.\"outputCredits\", 0) + step.output_credits, \
             \"updatedAt\" = now() \
         FROM step WHERE t.id = $1"
    )))
    .bind(turn_id)
    .bind(thread_id)
    .bind(input_tokens as f64)
    .bind(output_tokens as f64)
    .bind(cache_read_tokens)
    .bind(cache_creation_tokens)
    .bind(input_credits_micro)
    .bind(output_credits_micro)
    .execute(pool)
    .await
    .map_err(internal)?;

    if let Some(thread_id) = thread_id {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{schema}\".\"{THREAD_TABLE}\" \
             SET \"totalInputTokens\" = \"totalInputTokens\" + $2::double precision, \
                 \"totalOutputTokens\" = \"totalOutputTokens\" + $3::double precision, \
                 \"totalCacheReadTokens\" = \"totalCacheReadTokens\" + $4::numeric, \
                 \"totalCacheCreationTokens\" = \"totalCacheCreationTokens\" + $5::numeric, \
                 \"totalInputCredits\" = \"totalInputCredits\" + $6::numeric, \
                 \"totalOutputCredits\" = \"totalOutputCredits\" + $7::numeric, \
                 \"updatedAt\" = now() \
             WHERE id = $1"
        )))
        .bind(thread_id)
        .bind(input_tokens as f64)
        .bind(output_tokens as f64)
        .bind(cache_read_tokens)
        .bind(cache_creation_tokens)
        .bind(input_credits_micro)
        .bind(output_credits_micro)
        .execute(pool)
        .await
        .map_err(internal)?;
    }

    Ok(())
}

pub async fn latest_turn(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<(Uuid, String)>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT id, status FROM \"{schema}\".\"{TURN_TABLE}\" \
         WHERE \"threadId\" = $1 ORDER BY \"createdAt\" DESC, \"id\" DESC LIMIT 1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some((
        row.try_get::<Uuid, _>("id").map_err(internal)?,
        row.try_get::<String, _>("status").map_err(internal)?,
    )))
}

pub async fn delete_turn(pool: &PgPool, schema: &str, turn_id: Uuid) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM \"{schema}\".\"{TURN_TABLE}\" WHERE id = $1"
    )))
    .bind(turn_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

/// The reference writes `status` only for a queued row; a direct write keeps the column default.
pub struct NewMessage<'a> {
    pub message_id: Uuid,
    pub thread_id: Uuid,
    pub turn_id: Option<Uuid>,
    pub role: &'a str,
    pub status: Option<&'a str>,
    pub sender_workspace_member_id: Option<Uuid>,
    pub sender_application_id: Option<Uuid>,
}

pub async fn insert_message(
    pool: &PgPool,
    schema: &str,
    row: &NewMessage<'_>,
) -> Result<(), GraphQlError> {
    let message_id = row.message_id;
    let thread_id = row.thread_id;
    let turn_id = row.turn_id;
    let role = row.role;
    let status = row.status;
    let sender_workspace_member_id = row.sender_workspace_member_id;
    let sender_application_id = row.sender_application_id;
    let mut columns = String::from("id, \"threadId\", \"turnId\", role, \"processedAt\"");
    let mut values = String::from("$1, $2, $3, $4, now()");
    let mut next = 5;

    if status.is_some() {
        columns.push_str(", status");
        values.push_str(", $5");
        next = 6;
    }
    if sender_workspace_member_id.is_some() {
        columns.push_str(", \"senderWorkspaceMemberId\"");
        values.push_str(&format!(", ${next}"));
        next += 1;
    }
    if sender_application_id.is_some() {
        columns.push_str(", \"senderApplicationId\"");
        values.push_str(&format!(", ${next}"));
    }

    let mut query = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{MESSAGE_TABLE}\" ({columns}) VALUES ({values})"
    )))
    .bind(message_id)
    .bind(thread_id)
    .bind(turn_id)
    .bind(role);

    if let Some(status) = status {
        query = query.bind(status);
    }
    if let Some(member_id) = sender_workspace_member_id {
        query = query.bind(member_id);
    }
    if let Some(application_id) = sender_application_id {
        query = query.bind(application_id);
    }

    query.execute(pool).await.map_err(internal)?;
    Ok(())
}

pub struct QueuedMessage<'a> {
    pub message_id: Uuid,
    pub thread_id: Uuid,
    pub role: &'a str,
    pub status: &'a str,
    pub sender_workspace_member_id: Option<Uuid>,
    pub sender_application_id: Option<Uuid>,
}

pub async fn insert_queued_message(
    pool: &PgPool,
    schema: &str,
    row: &QueuedMessage<'_>,
) -> Result<(), GraphQlError> {
    let message_id = row.message_id;
    let thread_id = row.thread_id;
    let role = row.role;
    let status = row.status;
    let sender_workspace_member_id = row.sender_workspace_member_id;
    let sender_application_id = row.sender_application_id;
    let mut columns = String::from("id, \"threadId\", \"turnId\", role, \"agentId\", status");
    let mut values = String::from("$1, $2, NULL, $3, NULL, $4");
    let mut next = 5;

    if sender_workspace_member_id.is_some() {
        columns.push_str(", \"senderWorkspaceMemberId\"");
        values.push_str(&format!(", ${next}"));
        next += 1;
    }
    if sender_application_id.is_some() {
        columns.push_str(", \"senderApplicationId\"");
        values.push_str(&format!(", ${next}"));
    }

    let mut query = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{MESSAGE_TABLE}\" ({columns}) VALUES ({values})"
    )))
    .bind(message_id)
    .bind(thread_id)
    .bind(role)
    .bind(status);

    if let Some(member_id) = sender_workspace_member_id {
        query = query.bind(member_id);
    }
    if let Some(application_id) = sender_application_id {
        query = query.bind(application_id);
    }

    query.execute(pool).await.map_err(internal)?;
    Ok(())
}

pub async fn has_queued_messages(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"threadId\" = $1 AND status = 'queued' LIMIT 1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

pub async fn promote_queued_message(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    thread_id: Uuid,
    turn_id: Uuid,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{MESSAGE_TABLE}\" \
         SET status = 'sent', \"processedAt\" = now(), \"turnId\" = $3, \"updatedAt\" = now() \
         WHERE id = $1 AND \"threadId\" = $2 AND status = 'queued'"
    )))
    .bind(message_id)
    .bind(thread_id)
    .bind(turn_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub fn part_columns(part: &Value, order_index: usize) -> PartColumns {
    let part_type = part
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("text")
        .to_string();

    PartColumns {
        order_index: order_index as f64,
        part_type,
        text_content: part.get("text").and_then(Value::as_str).map(str::to_string),
        reasoning_content: part
            .get("text")
            .and_then(Value::as_str)
            .filter(|_| part.get("type").and_then(Value::as_str) == Some("reasoning"))
            .map(str::to_string),
        tool_name: part
            .get("toolName")
            .and_then(Value::as_str)
            .map(str::to_string),
        tool_call_id: part
            .get("toolCallId")
            .and_then(Value::as_str)
            .map(str::to_string),
        tool_input: part.get("input").cloned(),
        tool_output: part.get("output").cloned(),
        state: part
            .get("state")
            .and_then(Value::as_str)
            .map(str::to_string),
        error_message: part
            .get("errorText")
            .and_then(Value::as_str)
            .map(str::to_string),
        file_id: part
            .get("fileId")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok()),
        file_filename: part
            .get("filename")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

pub struct PartColumns {
    pub order_index: f64,
    pub part_type: String,
    pub text_content: Option<String>,
    pub reasoning_content: Option<String>,
    pub tool_name: Option<String>,
    pub tool_call_id: Option<String>,
    pub tool_input: Option<Value>,
    pub tool_output: Option<Value>,
    pub state: Option<String>,
    pub error_message: Option<String>,
    pub file_id: Option<Uuid>,
    pub file_filename: Option<String>,
}

pub fn is_skipped_part_type(part_type: &str) -> bool {
    matches!(
        part_type,
        "data-compaction" | "data-code-execution" | "data-thread-title"
    )
}

pub async fn insert_parts(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    parts: &[Value],
) -> Result<(), GraphQlError> {
    for (index, part) in parts.iter().enumerate() {
        let columns = part_columns(part, index);

        if is_skipped_part_type(&columns.part_type) {
            continue;
        }

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{schema}\".\"{PART_TABLE}\" \
             (id, \"messageId\", \"orderIndex\", type, \"textContent\", \"reasoningContent\", \
              \"toolName\", \"toolCallId\", \"toolInput\", \"toolOutput\", state, \"errorMessage\", \
              \"fileId\", \"fileFilename\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::jsonb, $10::jsonb, $11, $12, $13, $14)"
        )))
        .bind(Uuid::new_v4())
        .bind(message_id)
        .bind(columns.order_index)
        .bind(&columns.part_type)
        .bind(if columns.part_type == "reasoning" {
            None
        } else {
            columns.text_content.clone()
        })
        .bind(columns.reasoning_content.clone())
        .bind(columns.tool_name.clone())
        .bind(columns.tool_call_id.clone())
        .bind(columns.tool_input.clone())
        .bind(columns.tool_output.clone())
        .bind(columns.state.clone())
        .bind(columns.error_message.clone())
        .bind(columns.file_id)
        .bind(columns.file_filename.clone())
        .execute(pool)
        .await
        .map_err(internal)?;
    }

    Ok(())
}

pub async fn replace_message_parts(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    parts: &[Value],
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM \"{schema}\".\"{PART_TABLE}\" WHERE \"messageId\" = $1"
    )))
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    insert_parts(pool, schema, message_id, parts).await
}

pub async fn set_pending_question(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    message_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \"pendingQuestionMessageId\" = $2, \"updatedAt\" = now() \
         WHERE id = $1"
    )))
    .bind(thread_id)
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn close_pending_question_claim(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    message_id: Uuid,
    active_stream_id: Option<&str>,
) -> Result<bool, GraphQlError> {
    let claim_clause = match active_stream_id {
        Some(_) => "\"activeStreamId\" = $3",
        None => "\"activeStreamId\" IS NULL",
    };
    let mut query = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \"pendingQuestionMessageId\" = NULL, \
         \"updatedAt\" = now() \
         WHERE id = $1 AND \"pendingQuestionMessageId\" = $2 AND {claim_clause}"
    )))
    .bind(thread_id)
    .bind(message_id);

    if let Some(stream_id) = active_stream_id {
        query = query.bind(stream_id);
    }

    let result = query.execute(pool).await.map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

#[derive(Clone, Debug)]
pub struct ToolPartRow {
    pub id: Uuid,
    pub message_id: Uuid,
    pub tool_name: Option<String>,
    pub tool_input: Option<Value>,
    pub tool_output: Option<Value>,
}

pub fn awaiting_part_filter(names: &[&str]) -> String {
    let list = names
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(", ");

    format!("p.\"toolName\" IN ({list}) AND p.\"toolOutput\"->'result'->>'status' = 'pending'")
}

fn part_row(row: &sqlx::postgres::PgRow) -> Result<ToolPartRow, GraphQlError> {
    Ok(ToolPartRow {
        id: row.try_get::<Uuid, _>("id").map_err(internal)?,
        message_id: row.try_get::<Uuid, _>("messageId").map_err(internal)?,
        tool_name: row
            .try_get::<Option<String>, _>("toolName")
            .map_err(internal)?,
        tool_input: row
            .try_get::<Option<Value>, _>("toolInput")
            .map_err(internal)?,
        tool_output: row
            .try_get::<Option<Value>, _>("toolOutput")
            .map_err(internal)?,
    })
}

pub async fn find_tool_part(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    tool_call_id: &str,
) -> Result<Option<ToolPartRow>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT p.id, p.\"messageId\", p.\"toolName\", p.\"toolInput\", p.\"toolOutput\" \
         FROM \"{schema}\".\"{PART_TABLE}\" p \
         JOIN \"{schema}\".\"{MESSAGE_TABLE}\" m ON m.id = p.\"messageId\" \
         WHERE p.\"toolCallId\" = $1 AND m.\"threadId\" = $2 AND m.\"deletedAt\" IS NULL \
           AND p.\"deletedAt\" IS NULL \
         ORDER BY p.\"createdAt\" ASC, p.id ASC LIMIT 1"
    )))
    .bind(tool_call_id)
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    part_row(&row).map(Some)
}

pub async fn awaiting_tool_parts(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
) -> Result<Vec<ToolPartRow>, GraphQlError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT p.id, p.\"messageId\", p.\"toolName\", p.\"toolInput\", p.\"toolOutput\" \
         FROM \"{schema}\".\"{PART_TABLE}\" p \
         WHERE p.\"messageId\" = $1 AND p.\"deletedAt\" IS NULL AND {} \
         ORDER BY p.\"createdAt\" ASC, p.id ASC",
        awaiting_part_filter(&crate::ai::step_loop::pausing_tool_names())
    )))
    .bind(message_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;

    rows.iter().map(part_row).collect()
}

pub async fn turn_prompt_sender_application_id(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    turn_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"senderApplicationId\" FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"threadId\" = $1 AND \"turnId\" = $2 AND role = 'user' AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\" ASC, id ASC LIMIT 1"
    )))
    .bind(thread_id)
    .bind(turn_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    row.try_get::<Option<Uuid>, _>("senderApplicationId")
        .map_err(internal)
}

pub async fn tool_call_message_turn_id(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    message_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"turnId\" FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE id = $1 AND \"threadId\" = $2 AND role = 'assistant' AND \"deletedAt\" IS NULL"
    )))
    .bind(message_id)
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    row.try_get::<Option<Uuid>, _>("turnId").map_err(internal)
}

pub async fn record_tool_call_answer(
    pool: &PgPool,
    schema: &str,
    part_id: Uuid,
    tool_output: &Value,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{PART_TABLE}\" \
         SET \"toolOutput\" = $2::jsonb, state = 'output-available', \"updatedAt\" = now() \
         WHERE id = $1"
    )))
    .bind(part_id)
    .bind(tool_output)
    .execute(pool)
    .await
    .map_err(internal)?;

    Ok(())
}

pub async fn close_pending_question(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    message_id: Uuid,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" \
         SET \"pendingQuestionMessageId\" = NULL, \"updatedAt\" = now() \
         WHERE id = $1 AND \"pendingQuestionMessageId\" = $2"
    )))
    .bind(thread_id)
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(internal)?;

    Ok(result.rows_affected() == 1)
}

pub async fn end_waiting_turn(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    status: &str,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{TURN_TABLE}\" t SET status = $2, \"endedAt\" = now(), \"updatedAt\" = now() \
         FROM \"{schema}\".\"{MESSAGE_TABLE}\" m \
         WHERE m.id = $1 AND m.\"turnId\" = t.id AND t.status = 'waiting_for_input'"
    )))
    .bind(message_id)
    .bind(status)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub async fn awaiting_answer_message_id(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT p.\"messageId\" FROM \"{schema}\".\"{PART_TABLE}\" p \
         JOIN \"{schema}\".\"{MESSAGE_TABLE}\" m ON m.id = p.\"messageId\" \
         WHERE m.\"threadId\" = $1 AND {} \
           AND m.\"deletedAt\" IS NULL AND p.\"deletedAt\" IS NULL \
         ORDER BY p.\"createdAt\" DESC LIMIT 1",
        awaiting_part_filter(&crate::ai::step_loop::pausing_tool_names())
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    Ok(row.map(|(message_id,)| message_id))
}

pub async fn close_pausing_parts(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
) -> Result<u64, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{PART_TABLE}\" SET state = 'paused', \"updatedAt\" = now() \
         WHERE \"messageId\" = $1 AND state IN ('pending', 'streaming')"
    )))
    .bind(message_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected())
}

pub async fn message_texts(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Vec<(String, String)>, GraphQlError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT m.role, COALESCE(p.\"textContent\", '') AS text \
         FROM \"{schema}\".\"{MESSAGE_TABLE}\" m \
         JOIN \"{schema}\".\"{PART_TABLE}\" p ON p.\"messageId\" = m.id \
         WHERE m.\"threadId\" = $1 AND m.status = 'sent' AND m.\"deletedAt\" IS NULL \
           AND p.type = 'text' AND p.\"deletedAt\" IS NULL \
         ORDER BY m.\"createdAt\" ASC, p.\"orderIndex\" ASC"
    )))
    .bind(thread_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;

    let mut texts = Vec::with_capacity(rows.len());
    for row in rows {
        texts.push((
            row.try_get::<String, _>("role").map_err(internal)?,
            row.try_get::<String, _>("text").map_err(internal)?,
        ));
    }

    Ok(texts)
}

pub fn ui_parts(text: &str, file_attachments: &[Value]) -> Vec<Value> {
    let mut parts = vec![serde_json::json!({"type": "text", "text": text})];

    for attachment in file_attachments {
        parts.push(serde_json::json!({
            "type": "file",
            "mediaType": attachment.get("mediaType").cloned().unwrap_or(Value::Null),
            "filename": attachment.get("filename").cloned().unwrap_or(Value::Null),
            "url": "",
            "fileId": attachment.get("id").cloned().unwrap_or(Value::Null),
        }));
    }

    parts
}

pub async fn thread_exists(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{THREAD_TABLE}\" WHERE id = $1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

pub async fn turn_exists(pool: &PgPool, schema: &str, turn_id: Uuid) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{TURN_TABLE}\" WHERE id = $1"
    )))
    .bind(turn_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

pub struct MemberMessageProbe {
    pub turn_id: Option<Uuid>,
    pub status: String,
}

pub async fn find_member_message(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    thread_id: Uuid,
    workspace_member_id: Uuid,
) -> Result<Option<MemberMessageProbe>, GraphQlError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"turnId\", status FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE id = $1 AND \"threadId\" = $2 AND role = '{ROLE_USER}' \
           AND \"senderWorkspaceMemberId\" = $3"
    )))
    .bind(message_id)
    .bind(thread_id)
    .bind(workspace_member_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let Some(row) = row else {
        return Ok(None);
    };

    Ok(Some(MemberMessageProbe {
        turn_id: row.try_get::<Option<Uuid>, _>("turnId").map_err(internal)?,
        status: row.try_get::<String, _>("status").map_err(internal)?,
    }))
}

pub async fn has_messages(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    excluded_message_id: Option<Uuid>,
    excluded_turn_id: Option<Uuid>,
) -> Result<bool, GraphQlError> {
    let mut sql = format!(
        "SELECT 1 FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"threadId\" = $1 AND role != '{ROLE_SYSTEM}'"
    );
    let mut next = 2;

    if excluded_message_id.is_some() {
        sql.push_str(" AND id != ${next}");
        next += 1;
    }

    if excluded_turn_id.is_some() {
        sql.push_str(&format!(
            " AND (\"turnId\" IS NULL OR \"turnId\" != ${next})"
        ));
    }

    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(thread_id);

    if let Some(message_id) = excluded_message_id {
        query = query.bind(message_id);
    }

    if let Some(turn_id) = excluded_turn_id {
        query = query.bind(turn_id);
    }

    let row = query.fetch_optional(pool).await.map_err(internal)?;
    Ok(row.is_some())
}

pub async fn upsert_assistant_message(
    pool: &PgPool,
    schema: &str,
    message_id: Uuid,
    thread_id: Uuid,
    turn_id: Uuid,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{schema}\".\"{MESSAGE_TABLE}\" \
         (id, \"threadId\", \"turnId\", \"agentId\", role, \"processedAt\") \
         VALUES ($1, $2, $3, NULL, '{ROLE_ASSISTANT}', now()) \
         ON CONFLICT (id) DO UPDATE SET \"threadId\" = EXCLUDED.\"threadId\", \
             \"turnId\" = EXCLUDED.\"turnId\", \"agentId\" = NULL, \
             role = EXCLUDED.role, \"processedAt\" = EXCLUDED.\"processedAt\", \
             \"updatedAt\" = now()"
    )))
    .bind(message_id)
    .bind(thread_id)
    .bind(turn_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(())
}

pub async fn delete_assistant_messages_for_turn(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    turn_id: Uuid,
) -> Result<u64, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"threadId\" = $1 AND \"turnId\" = $2 AND role = '{ROLE_ASSISTANT}'"
    )))
    .bind(thread_id)
    .bind(turn_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected())
}

pub async fn set_assistant_participation(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
    expected: bool,
    value: bool,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema}\".\"{THREAD_TABLE}\" \
         SET \"isAssistantParticipant\" = $2, \"updatedAt\" = now() \
         WHERE id = $1 AND \"isAssistantParticipant\" = $3"
    )))
    .bind(thread_id)
    .bind(value)
    .bind(expected)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub struct UsageTotals<'a> {
    pub thread_id: Uuid,
    pub stream_id: &'a str,
    pub context_window_tokens: Option<i64>,
    pub conversation_size: i64,
    pub pending_question_message_id: Option<Uuid>,
    pub last_message_text: Option<&'a str>,
    pub sender_workspace_member_id: Option<Uuid>,
    pub should_record_activity: bool,
}

pub async fn update_usage_totals(
    pool: &PgPool,
    schema: &str,
    totals: &UsageTotals<'_>,
) -> Result<bool, GraphQlError> {
    let thread_id = totals.thread_id;
    let stream_id = totals.stream_id;
    let context_window_tokens = totals.context_window_tokens;
    let conversation_size = totals.conversation_size;
    let pending_question_message_id = totals.pending_question_message_id;
    let last_message_text = totals.last_message_text;
    let sender_workspace_member_id = totals.sender_workspace_member_id;
    let should_record_activity = totals.should_record_activity;
    let activity_clause = if should_record_activity {
        format!(
            "\"lastActivityAt\" = now(), \
             \"lastMessageText\" = left(NULLIF(btrim($6), ''), {LAST_MESSAGE_TEXT_MAX_LENGTH}), \
             \"lastMessageSenderWorkspaceMemberId\" = $7, "
        )
    } else {
        String::new()
    };
    let sql = format!(
        "WITH updated AS ( \
         UPDATE \"{schema}\".\"{THREAD_TABLE}\" SET \
             \"contextWindowTokens\" = $3, \"conversationSize\" = $4, \
             \"pendingQuestionMessageId\" = $5, {activity_clause}\"updatedAt\" = now() \
         WHERE id = $1 AND \"activeStreamId\" = $2 RETURNING id \
         ) SELECT id FROM updated"
    );
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(thread_id)
        .bind(stream_id)
        .bind(context_window_tokens)
        .bind(conversation_size)
        .bind(pending_question_message_id);

    if should_record_activity {
        query = query
            .bind(last_message_text)
            .bind(sender_workspace_member_id);
    }

    let row = query.fetch_optional(pool).await.map_err(internal)?;
    Ok(row.is_some())
}

pub async fn participant_member_ids(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Vec<Uuid>, GraphQlError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"workspaceMemberId\" FROM \"{schema}\".\"{PARTICIPANT_TABLE}\" \
         WHERE \"threadId\" = $1 AND \"deletedAt\" IS NULL"
    )))
    .bind(thread_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;

    Ok(rows
        .iter()
        .filter_map(|row| row.try_get::<Option<Uuid>, _>("workspaceMemberId").ok())
        .flatten()
        .collect())
}

pub async fn is_shared_beyond_member(
    pool: &PgPool,
    schema: &str,
    object_metadata_id: Uuid,
    thread_id: Uuid,
    owner_member_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{RECORD_SHARE_TABLE}\" \
         WHERE \"recordId\" = $1 AND \"objectMetadataId\" = $2 AND \"principalId\" != $3 LIMIT 1"
    )))
    .bind(thread_id)
    .bind(object_metadata_id)
    .bind(owner_member_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

pub async fn oldest_queued_message(
    pool: &PgPool,
    schema: &str,
    thread_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema}\".\"{MESSAGE_TABLE}\" \
         WHERE \"threadId\" = $1 AND status = '{MESSAGE_QUEUED}' \
         ORDER BY \"createdAt\" ASC LIMIT 1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.map(|(id,)| id))
}

pub async fn member_is_available(
    pool: &PgPool,
    schema: &str,
    workspace_id: Uuid,
    workspace_member_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT m.id FROM \"{schema}\".\"workspaceMember\" m \
         JOIN core.\"userWorkspace\" uw ON uw.\"userId\" = m.\"userId\" AND uw.\"workspaceId\" = $2 \
         WHERE m.id = $1 AND m.\"deletedAt\" IS NULL"
    )))
    .bind(workspace_member_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.is_some())
}

pub async fn assistant_mode_for_workspace(
    pool: &PgPool,
    workspace_id: Uuid,
    is_direct_message: bool,
) -> Result<String, GraphQlError> {
    let column = if is_direct_message {
        "aiChatDirectMessageAssistantMode"
    } else {
        "aiChatInboxAssistantMode"
    };
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT \"{column}\" AS mode FROM core.\"workspace\" WHERE id = $1"
    )))
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    let mode = row
        .and_then(|row| row.try_get::<Option<String>, _>("mode").ok())
        .flatten();

    if is_direct_message
        && !crate::ai::flags::read_flags(pool, workspace_id)
            .await?
            .is_inbox_enabled
    {
        return Ok(ASSISTANT_MODE_NEVER.to_string());
    }

    Ok(mode.unwrap_or_else(|| ASSISTANT_MODE_AUTOMATIC.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_literals_match_the_reference_enums() {
        assert_eq!(TURN_RUNNING, "running");
        assert_eq!(TURN_WAITING_FOR_INPUT, "waiting_for_input");
        assert_eq!(TURN_COMPLETED, "completed");
        assert_eq!(TURN_CANCELLED, "cancelled");
        assert_eq!(TURN_FAILED, "failed");
        assert_eq!(MESSAGE_QUEUED, "queued");
        assert_eq!(MESSAGE_SENT, "sent");
        assert_eq!(CONVERSATION_DIRECT_MESSAGE, "DIRECT_MESSAGE");
        assert!(is_final_turn_status(TURN_COMPLETED));
        assert!(is_final_turn_status(TURN_CANCELLED));
        assert!(is_final_turn_status(TURN_FAILED));
        assert!(
            !is_final_turn_status(TURN_WAITING_FOR_INPUT),
            "a waiting turn is not final: the reference keeps it open for the answer"
        );
        assert!(!is_final_turn_status(TURN_RUNNING));
    }

    #[test]
    fn a_direct_message_pair_orders_the_two_members_by_uuid_text() {
        let low = Uuid::parse_str("11111111-1111-1111-1111-111111111111").expect("valid uuid");
        let high = Uuid::parse_str("99999999-9999-9999-9999-999999999999").expect("valid uuid");

        assert_eq!(direct_message_pair(high, low), (low, high));
        assert_eq!(direct_message_pair(low, high), (low, high));
    }

    #[test]
    fn ui_parts_write_text_then_files_with_an_empty_url() {
        let parts = ui_parts(
            "hello",
            &[serde_json::json!({
                "id": "6f9d1b2c-3a4e-4d5f-9a8b-7c6d5e4f3a2b",
                "filename": "a.pdf",
                "mediaType": "application/pdf",
            })],
        );

        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0]["type"], "text");
        assert_eq!(parts[0]["text"], "hello");
        assert_eq!(parts[1]["type"], "file");
        assert_eq!(parts[1]["url"], "");
        assert_eq!(parts[1]["fileId"], "6f9d1b2c-3a4e-4d5f-9a8b-7c6d5e4f3a2b");
    }

    #[test]
    fn a_part_row_lands_on_the_columns_the_workspace_schema_declares() {
        let columns = part_columns(
            &serde_json::json!({"type": "tool-ask_user", "toolCallId": "call-1", "input": {"q": 1}}),
            3,
        );

        assert_eq!(columns.part_type, "tool-ask_user");
        assert_eq!(columns.tool_call_id.as_deref(), Some("call-1"));
        assert_eq!(columns.order_index, 3.0);
        assert_eq!(columns.tool_input, Some(serde_json::json!({"q": 1})));

        let reasoning = part_columns(
            &serde_json::json!({"type": "reasoning", "text": "think"}),
            0,
        );
        assert_eq!(reasoning.reasoning_content.as_deref(), Some("think"));

        assert!(is_skipped_part_type("data-compaction"));
        assert!(!is_skipped_part_type("text"));
    }
}
