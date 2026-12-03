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

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::ai::access;
    use crate::auth::middleware::AuthContext;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::GraphqlRequestBody;
    use crate::metadata::api::graphql::OperationKind;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use sqlx::Row;

    const DTO_KEYS: [&str; 14] = [
        "__typename",
        "contextWindowTokens",
        "conversationSize",
        "createdAt",
        "deletedAt",
        "id",
        "isAssistantParticipant",
        "title",
        "totalCacheReadTokens",
        "totalInputCredits",
        "totalInputTokens",
        "totalOutputCredits",
        "totalOutputTokens",
        "updatedAt",
    ];

    fn keys_of(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value
            .as_object()
            .map(|object| object.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();
        keys
    }

    fn sorted(keys: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = keys.iter().map(|key| key.to_string()).collect();
        out.sort();
        out
    }

    async fn answer(
        seeded: &SeededWorkspace,
        auth: &AuthContext,
        document: &str,
    ) -> Result<Value, GraphQlError> {
        let request = parse_request(GraphqlRequestBody {
            query: Some(document.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parses the chatThread document");
        let selected = select_operation(&request).expect("selects the chatThread operation");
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

    struct Caller {
        auth: AuthContext,
        member_id: Uuid,
    }

    async fn ready_caller(seeded: &SeededWorkspace) -> Caller {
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

        Caller {
            auth: access::db_tests::auth(seeded, &caller),
            member_id: caller.workspace_member_id,
        }
    }

    async fn created_thread(seeded: &SeededWorkspace, caller: &Caller) -> Uuid {
        let document = format!(
            "mutation {{ createChatThread {{ {} }} }}",
            DTO_KEYS.join(" ")
        );
        let value = answer(seeded, &caller.auth, document.as_str())
            .await
            .expect("createChatThread answers for the ready caller");

        Uuid::parse_str(value["id"].as_str().unwrap_or_default())
            .expect("the created thread id is a uuid")
    }

    async fn stamp_ledger(seeded: &SeededWorkspace, thread_id: Uuid) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"agentChatThread\" SET \"totalInputCredits\" = 1500000, \
             \"totalOutputCredits\" = 250000, \"totalInputTokens\" = 40, \
             \"totalOutputTokens\" = 60, \"conversationSize\" = 3 WHERE id = $1",
            seeded.schema_name
        )))
        .bind(thread_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("stamps the thread ledger columns");
    }

    async fn share_thread(
        seeded: &SeededWorkspace,
        thread_id: Uuid,
        principal_id: Uuid,
        level: &str,
    ) {
        let object_id = access::db_tests::thread_object_id(seeded).await;
        access::db_tests::insert_share(seeded, thread_id, object_id, principal_id, level, "MANUAL")
            .await;
    }

    fn read_document(thread_id: Uuid) -> String {
        format!(
            "query {{ chatThread(id: \"{thread_id}\") {{ {} }} }}",
            DTO_KEYS.join(" ")
        )
    }

    async fn share_levels(seeded: &SeededWorkspace, thread_id: Uuid) -> Vec<(String, Uuid)> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT \"accessLevel\"::text AS access_level, \"principalId\" \
             FROM \"{}\".\"recordShare\" WHERE \"recordId\" = $1",
            seeded.schema_name
        )))
        .bind(thread_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reads the thread shares");

        rows.into_iter()
            .map(|row| {
                (
                    row.try_get::<String, _>("access_level")
                        .expect("share access level"),
                    row.try_get::<Uuid, _>("principalId")
                        .expect("share principal"),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn the_owner_reads_the_dto_and_a_stranger_is_laundered_to_not_found() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded thread query workspace");
        let owner = ready_caller(&seeded).await;
        let stranger = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &owner).await;
        stamp_ledger(&seeded, thread_id).await;
        let document = read_document(thread_id);

        assert_eq!(
            share_levels(&seeded, thread_id).await,
            vec![("FULL".to_string(), owner.member_id)],
            "the create answer leaves exactly the OWNER/FULL share behind"
        );

        let value = answer(&seeded, &owner.auth, document.as_str())
            .await
            .expect("the owner reads the thread through the record grant");

        assert_eq!(
            keys_of(&value),
            sorted(&DTO_KEYS),
            "the chatThread query drifted from the reference dto"
        );
        assert_eq!(value["__typename"], "AgentChatThread");
        assert_eq!(value["id"], json!(thread_id.to_string()));
        assert_eq!(value["totalInputCredits"], json!(1.5));
        assert_eq!(value["totalOutputCredits"], json!(0.25));
        assert_eq!(value["totalInputTokens"], json!(40));
        assert_eq!(value["totalOutputTokens"], json!(60));
        assert_eq!(value["conversationSize"], json!(3));
        assert_eq!(value["totalCacheReadTokens"], json!(0));
        assert!(value["title"].is_null());
        assert!(value["deletedAt"].is_null());
        assert!(value["contextWindowTokens"].is_null());
        assert!(value["isAssistantParticipant"].as_bool().unwrap_or(false));
        assert!(value["createdAt"].is_string(), "timestamps are formatted");
        assert!(value["updatedAt"].is_string(), "timestamps are formatted");

        let denied = answer(&seeded, &stranger.auth, document.as_str())
            .await
            .expect_err("a member with the object read permission cannot read a private thread");

        assert_eq!(
            denied.code,
            crate::metadata::api::errors::NOT_FOUND,
            "the missing record grant is laundered into the not-found answer"
        );
        assert_eq!(errors::ai_code(&denied), Some(errors::THREAD_NOT_FOUND));
        assert_eq!(denied.message, errors::THREAD_NOT_FOUND_MESSAGE);
        assert_eq!(
            errors::extension_keys(&denied).join(","),
            "code,subCode,userFriendlyMessage"
        );

        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_shared_read_answers_the_query_root_and_a_none_level_does_not() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded shared thread workspace");
        let owner = ready_caller(&seeded).await;
        let reader = ready_caller(&seeded).await;
        let unshared = ready_caller(&seeded).await;
        let thread_id = created_thread(&seeded, &owner).await;
        let document = read_document(thread_id);

        share_thread(&seeded, thread_id, reader.member_id, "READ").await;
        share_thread(&seeded, thread_id, unshared.member_id, "NONE").await;

        let value = answer(&seeded, &reader.auth, document.as_str())
            .await
            .expect("a READ share reaches the query root");

        assert_eq!(value["id"], json!(thread_id.to_string()));
        assert_eq!(value["__typename"], "AgentChatThread");

        let denied = answer(&seeded, &unshared.auth, document.as_str())
            .await
            .expect_err("a NONE share does not reach the query root");

        assert_eq!(
            errors::ai_code(&denied),
            Some(errors::THREAD_NOT_FOUND),
            "the NONE level is outside the read access levels"
        );
        assert_eq!(
            share_levels(&seeded, thread_id).await.len(),
            3,
            "both share rows exist, so only the access level separates the two callers"
        );

        drop_workspace(&seeded).await;
    }
}
