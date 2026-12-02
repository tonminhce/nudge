use redis::aio::MultiplexedConnection;
use redis::AsyncCommands;
use redis::Script;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;

pub const STREAM_CHUNKS_TTL_SECONDS: u64 = 3600;
pub const CLAIM_TTL_SECONDS: u64 = 600;
pub const RUNNING_TTL_SECONDS: u64 = 30;
pub const REFRESH_INTERVAL_MS: u64 = 5_000;
pub const AGENT_CHAT_CHANNEL: &str = "AGENT_CHAT_CHANNEL";
pub const CANCEL_CHANNEL_PREFIX: &str = "ai-stream:cancel";
pub const CANCEL_MESSAGE: &str = "cancel";
pub const RUNNING_TURN_STATUS: &str = "running";
pub const CANCELLED_TURN_STATUS: &str = "cancelled";
pub const FAILED_TURN_STATUS: &str = "failed";

const CHUNKS_KEY_PREFIX: &str = "agent-chat-stream-chunks:";
const OWNER_KEY_PREFIX: &str = "agent-chat-stream-owner:";
const ALIVE_KEY_PREFIX: &str = "agent-chat-stream-alive:";
const THREAD_TABLE: &str = "agentChatThread";
const RESET_OWNED_STREAM_STATE_SCRIPT: &str = "if redis.call('GET', KEYS[2]) == ARGV[1] then\n  \
    return redis.call('DEL', KEYS[1], KEYS[2])\nend\nreturn 0";

pub fn chunks_key(thread_id: Uuid) -> String {
    format!("{CHUNKS_KEY_PREFIX}{thread_id}")
}

pub fn owner_key(thread_id: Uuid) -> String {
    format!("{OWNER_KEY_PREFIX}{thread_id}")
}

pub fn alive_key(stream_id: &str) -> String {
    format!("{ALIVE_KEY_PREFIX}{stream_id}")
}

pub fn cancel_channel(thread_id: Uuid, stream_id: &str) -> String {
    format!("{CANCEL_CHANNEL_PREFIX}:{thread_id}:{stream_id}")
}

pub fn agent_chat_channel(workspace_id: Uuid, thread_id: Uuid) -> String {
    format!("{AGENT_CHAT_CHANNEL}:{workspace_id}:{thread_id}")
}

pub fn event_payload(thread_id: Uuid, event: &Value) -> Value {
    serde_json::json!({
        "onAgentChatEvent": {
            "threadId": thread_id.to_string(),
            "event": event,
        }
    })
}

fn internal(error: impl std::fmt::Display) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

async fn connection(client: &redis::Client) -> Result<MultiplexedConnection, GraphQlError> {
    client
        .get_multiplexed_async_connection()
        .await
        .map_err(internal)
}

pub fn new_stream_id() -> String {
    Uuid::new_v4().simple().to_string()
}

pub async fn mark_claimed(client: &redis::Client, stream_id: &str) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let _: () = conn
        .set_ex(alive_key(stream_id), "1", CLAIM_TTL_SECONDS)
        .await
        .map_err(internal)?;
    Ok(())
}

pub async fn mark_running(client: &redis::Client, stream_id: &str) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let _: () = conn
        .set_ex(alive_key(stream_id), "1", RUNNING_TTL_SECONDS)
        .await
        .map_err(internal)?;
    Ok(())
}

pub async fn is_alive(client: &redis::Client, stream_id: &str) -> bool {
    match connection(client).await {
        Ok(mut conn) => match conn.exists::<_, i64>(alive_key(stream_id)).await {
            Ok(exists) => exists == 1,
            Err(_) => true,
        },
        Err(_) => true,
    }
}

pub async fn clear_heartbeat(client: &redis::Client, stream_id: &str) {
    if let Ok(mut conn) = connection(client).await {
        let _: redis::RedisResult<i64> = conn.del(alive_key(stream_id)).await;
    }
}

pub async fn start_stream_state(
    client: &redis::Client,
    thread_id: Uuid,
    stream_id: &str,
) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let _: () = redis::pipe()
        .atomic()
        .del(chunks_key(thread_id))
        .ignore()
        .set_ex(owner_key(thread_id), stream_id, STREAM_CHUNKS_TTL_SECONDS)
        .ignore()
        .query_async(&mut conn)
        .await
        .map_err(internal)?;
    Ok(())
}

pub fn is_catchup_clearing(event_type: &str) -> bool {
    matches!(
        event_type,
        "message-persisted" | "stream-ended" | "credits-exhausted"
    )
}

pub async fn publish_event(
    client: &redis::Client,
    workspace_id: Uuid,
    thread_id: Uuid,
    event: &Value,
) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let payload = serde_json::to_string(&event_payload(thread_id, event)).map_err(internal)?;
    let _: () = conn
        .publish(agent_chat_channel(workspace_id, thread_id), payload)
        .await
        .map_err(internal)?;
    Ok(())
}

pub async fn publish(
    client: &redis::Client,
    workspace_id: Uuid,
    thread_id: Uuid,
    event: &Value,
    should_keep_catchup: bool,
) -> Result<(), GraphQlError> {
    let published = if should_keep_catchup {
        keep_catchup(client, thread_id, event).await?
    } else {
        event.clone()
    };

    publish_event(client, workspace_id, thread_id, &published).await
}

pub async fn keep_catchup(
    client: &redis::Client,
    thread_id: Uuid,
    event: &Value,
) -> Result<Value, GraphQlError> {
    let mut conn = connection(client).await?;
    let event_type = event.get("type").and_then(Value::as_str).unwrap_or("");

    if event_type == "stream-chunk" {
        let encoded =
            serde_json::to_string(event.get("chunk").unwrap_or(&Value::Null)).map_err(internal)?;
        let key = chunks_key(thread_id);
        let seq: i64 = conn.rpush(&key, encoded).await.map_err(internal)?;
        let _: () = conn
            .expire(&key, STREAM_CHUNKS_TTL_SECONDS as i64)
            .await
            .map_err(internal)?;
        let _: () = conn
            .expire(owner_key(thread_id), STREAM_CHUNKS_TTL_SECONDS as i64)
            .await
            .map_err(internal)?;

        return Ok(serde_json::json!({
            "type": event_type,
            "threadId": event.get("threadId").cloned().unwrap_or(Value::Null),
            "chunk": event.get("chunk").cloned().unwrap_or(Value::Null),
            "seq": seq,
        }));
    }

    if is_catchup_clearing(event_type) {
        let _: () = conn.del(chunks_key(thread_id)).await.map_err(internal)?;
    }

    Ok(event.clone())
}

pub async fn accumulated_chunks(
    client: &redis::Client,
    thread_id: Uuid,
) -> Result<(Vec<Value>, i64), GraphQlError> {
    let mut conn = connection(client).await?;
    let raw: Vec<String> = conn
        .lrange(chunks_key(thread_id), 0, -1)
        .await
        .map_err(internal)?;
    let mut chunks = Vec::with_capacity(raw.len());

    for entry in raw {
        chunks.push(serde_json::from_str(&entry).map_err(internal)?);
    }

    let max_seq = i64::try_from(chunks.len()).map_err(internal)?;
    Ok((chunks, max_seq))
}

pub async fn reset_stream_state(
    client: &redis::Client,
    thread_id: Uuid,
) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let _: () = conn.del(chunks_key(thread_id)).await.map_err(internal)?;
    Ok(())
}

pub async fn reset_owned_stream_state(
    client: &redis::Client,
    thread_id: Uuid,
    stream_id: &str,
) -> Result<bool, GraphQlError> {
    let mut conn = connection(client).await?;
    let deleted: i64 = Script::new(RESET_OWNED_STREAM_STATE_SCRIPT)
        .key(chunks_key(thread_id))
        .key(owner_key(thread_id))
        .arg(stream_id)
        .invoke_async(&mut conn)
        .await
        .map_err(internal)?;
    Ok(deleted > 0)
}

pub async fn cancel_stream(
    client: &redis::Client,
    thread_id: Uuid,
    stream_id: &str,
) -> Result<(), GraphQlError> {
    let mut conn = connection(client).await?;
    let _: () = conn
        .publish(cancel_channel(thread_id, stream_id), CANCEL_MESSAGE)
        .await
        .map_err(internal)?;
    Ok(())
}

pub fn release_stream_claim_sql(schema_name: &str) -> String {
    format!(
        "WITH released AS ( \
         UPDATE \"{schema_name}\".\"agentChatThread\" \
         SET \"activeStreamId\" = NULL, \"updatedAt\" = now() \
         WHERE id = $1 AND \"activeStreamId\" = $2 RETURNING id \
         ), ended AS ( \
         UPDATE \"{schema_name}\".\"agentTurn\" \
         SET \"status\" = $3, \"error\" = $4::jsonb, \"endedAt\" = now(), \"updatedAt\" = now() \
         WHERE $3::text IS NOT NULL AND \"threadId\" IN (SELECT id FROM released) \
           AND \"status\" = '{RUNNING_TURN_STATUS}' RETURNING id \
         ) SELECT id FROM released"
    )
}

pub async fn try_claim_stream(
    pool: &PgPool,
    schema_name: &str,
    thread_id: Uuid,
    stream_id: &str,
) -> Result<bool, GraphQlError> {
    let result = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE \"{schema_name}\".\"agentChatThread\" \
         SET \"activeStreamId\" = $2, \"updatedAt\" = now() \
         WHERE id = $1 AND \"activeStreamId\" IS NULL"
    )))
    .bind(thread_id)
    .bind(stream_id)
    .execute(pool)
    .await
    .map_err(internal)?;
    Ok(result.rows_affected() == 1)
}

pub fn claim_where_pending_question_sql(schema_name: &str) -> String {
    format!(
        "UPDATE \"{schema_name}\".\"{THREAD_TABLE}\" \
         SET \"activeStreamId\" = $2, \"updatedAt\" = now() \
         WHERE id = $1 AND \"activeStreamId\" IS NULL AND \"pendingQuestionMessageId\" = $3 \
         RETURNING id"
    )
}

pub async fn try_claim_stream_where_pending_question(
    pool: &PgPool,
    schema_name: &str,
    thread_id: Uuid,
    stream_id: &str,
    message_id: Uuid,
) -> Result<bool, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(claim_where_pending_question_sql(
        schema_name,
    )))
    .bind(thread_id)
    .bind(stream_id)
    .bind(message_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;

    Ok(row.is_some())
}

pub async fn release_stream_claim(
    pool: &PgPool,
    schema_name: &str,
    thread_id: Uuid,
    stream_id: &str,
    end_running_turn_status: Option<&str>,
    turn_error: Option<&Value>,
) -> Result<bool, GraphQlError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(release_stream_claim_sql(schema_name)))
        .bind(thread_id)
        .bind(stream_id)
        .bind(end_running_turn_status)
        .bind(turn_error)
        .fetch_optional(pool)
        .await
        .map_err(internal)?;
    Ok(rows.is_some())
}

pub async fn thread_active_stream_id(
    pool: &PgPool,
    schema_name: &str,
    thread_id: Uuid,
) -> Result<Option<String>, GraphQlError> {
    let row: Option<(Option<String>,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT \"activeStreamId\" FROM \"{schema_name}\".\"agentChatThread\" WHERE id = $1"
    )))
    .bind(thread_id)
    .fetch_optional(pool)
    .await
    .map_err(internal)?;
    Ok(row.and_then(|(active_stream_id,)| active_stream_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread_id() -> Uuid {
        Uuid::parse_str("6f9d1b2c-3a4e-4d5f-9a8b-7c6d5e4f3a2b").expect("valid uuid")
    }

    fn workspace_id() -> Uuid {
        Uuid::parse_str("1a2b3c4d-5e6f-4708-9aab-cd0e1f2a3b4c").expect("valid uuid")
    }

    #[test]
    fn keys_and_channels_use_the_reference_names() {
        let thread = thread_id();
        let workspace = workspace_id();
        assert_eq!(
            chunks_key(thread),
            format!("agent-chat-stream-chunks:{thread}")
        );
        assert_eq!(
            owner_key(thread),
            format!("agent-chat-stream-owner:{thread}")
        );
        assert_eq!(alive_key("abc123"), "agent-chat-stream-alive:abc123");
        assert_eq!(
            cancel_channel(thread, "abc123"),
            format!("ai-stream:cancel:{thread}:abc123")
        );
        assert_eq!(
            agent_chat_channel(workspace, thread),
            format!("AGENT_CHAT_CHANNEL:{workspace}:{thread}")
        );
    }

    #[test]
    fn the_heartbeat_ttl_pair_matches_the_reference() {
        assert_eq!(STREAM_CHUNKS_TTL_SECONDS, 3600);
        assert_eq!(CLAIM_TTL_SECONDS, 600);
        assert_eq!(RUNNING_TTL_SECONDS, 30);
        assert_eq!(REFRESH_INTERVAL_MS, 5_000);
    }

    #[test]
    fn the_published_envelope_wraps_the_event_under_the_subscription_field() {
        let event = serde_json::json!({"type": "stream-chunk", "chunk": {"text": "hi"}});
        let value = event_payload(thread_id(), &event);
        assert_eq!(
            value["onAgentChatEvent"]["threadId"],
            thread_id().to_string()
        );
        assert_eq!(value["onAgentChatEvent"]["event"]["type"], "stream-chunk");
        assert_eq!(value["onAgentChatEvent"]["event"]["chunk"]["text"], "hi");
        assert!(value.get("event").is_none());
    }

    #[test]
    fn only_the_three_terminal_events_clear_catchup() {
        assert!(is_catchup_clearing("message-persisted"));
        assert!(is_catchup_clearing("stream-ended"));
        assert!(is_catchup_clearing("credits-exhausted"));
        assert!(!is_catchup_clearing("stream-chunk"));
        assert!(!is_catchup_clearing("stream-error"));
    }

    #[test]
    fn the_release_statement_keeps_the_claim_and_end_turn_arms() {
        let sql = release_stream_claim_sql("workspace_test");
        assert!(sql.contains(
            "UPDATE \"workspace_test\".\"agentChatThread\" SET \"activeStreamId\" = NULL, \"updatedAt\" = now()"
        ));
        assert!(sql.contains("WHERE id = $1 AND \"activeStreamId\" = $2"));
        assert!(sql.contains("UPDATE \"workspace_test\".\"agentTurn\" SET \"status\" = $3, \"error\" = $4::jsonb, \"endedAt\" = now(), \"updatedAt\" = now()"));
        assert!(sql.contains("WHERE $3::text IS NOT NULL"));
        assert!(sql.contains("AND \"status\" = 'running'"));
        assert!(sql.ends_with("SELECT id FROM released"));
    }

    #[test]
    fn a_generated_stream_id_is_opaque_text() {
        let first = new_stream_id();
        let second = new_stream_id();
        assert_eq!(first.len(), 32);
        assert_ne!(first, second);
        assert!(!first.contains('-'));
    }

    #[tokio::test]
    async fn catchup_keeps_only_the_live_stream_owner_and_numbers_each_chunk() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = redis::Client::open(url.as_str()).expect("redis client");
        let thread = Uuid::new_v4();
        let owner = new_stream_id();
        start_stream_state(&client, thread, &owner)
            .await
            .expect("stream state started");
        let first = keep_catchup(
            &client,
            thread,
            &serde_json::json!({"type": "stream-chunk", "threadId": thread.to_string(), "chunk": {"text": "a"}}),
        )
        .await
        .expect("first chunk");
        let second = keep_catchup(
            &client,
            thread,
            &serde_json::json!({"type": "stream-chunk", "threadId": thread.to_string(), "chunk": {"text": "b"}}),
        )
        .await
        .expect("second chunk");
        assert_eq!(first["seq"], 1);
        assert_eq!(second["seq"], 2);
        let (chunks, max_seq) = accumulated_chunks(&client, thread)
            .await
            .expect("chunks read");
        assert_eq!(chunks.len(), 2);
        assert_eq!(max_seq, 2);
        assert_eq!(chunks[0]["text"], "a");
        let cleared = reset_owned_stream_state(&client, thread, "someone-else")
            .await
            .expect("stale reset attempted");
        assert!(
            !cleared,
            "a stale release must not delete the chunks of the stream that started after it"
        );
        let (kept, _) = accumulated_chunks(&client, thread)
            .await
            .expect("chunks still readable after a stale reset");
        assert_eq!(kept.len(), 2);
        let owned = reset_owned_stream_state(&client, thread, &owner)
            .await
            .expect("owner reset");
        assert!(owned, "the owning stream resets its own state");
        let (gone, gone_seq) = accumulated_chunks(&client, thread)
            .await
            .expect("chunks read after the owner reset");
        assert!(gone.is_empty());
        assert_eq!(gone_seq, 0);
        let mut conn = client
            .get_multiplexed_async_connection()
            .await
            .expect("conn");
        let owner_now: Option<String> = conn.get(owner_key(thread)).await.expect("owner read");
        assert_eq!(owner_now, None, "the reset clears the owner marker too");
    }

    #[tokio::test]
    async fn a_dead_heartbeat_never_reads_back_as_alive() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = redis::Client::open(url.as_str()).expect("redis client");
        let stream_id = new_stream_id();
        assert!(!is_alive(&client, &stream_id).await);
        mark_claimed(&client, &stream_id).await.expect("claimed");
        assert!(is_alive(&client, &stream_id).await);
        clear_heartbeat(&client, &stream_id).await;
        assert!(
            !is_alive(&client, &stream_id).await,
            "clearing the heartbeat makes the stream reapable"
        );
    }
}
