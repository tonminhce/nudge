use sqlx::PgPool;
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;

pub const IS_AI_CHAT_INBOX_ENABLED: &str = "IS_AI_CHAT_INBOX_ENABLED";
pub const IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED: &str =
    "IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED";

pub async fn is_feature_enabled(
    pool: &PgPool,
    workspace_id: Uuid,
    key: &str,
) -> Result<bool, GraphQlError> {
    let row: Option<(bool,)> = sqlx::query_as(
        "SELECT value FROM core.\"featureFlag\" WHERE \"workspaceId\" = $1 AND key = $2 \
         ORDER BY \"updatedAt\" DESC LIMIT 1",
    )
    .bind(workspace_id)
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(row.map(|(value,)| value).unwrap_or(false))
}

pub async fn read_flags(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<ChatFlags, GraphQlError> {
    Ok(ChatFlags {
        is_inbox_enabled: is_feature_enabled(pool, workspace_id, IS_AI_CHAT_INBOX_ENABLED).await?,
        is_direct_message_identity_enabled: is_feature_enabled(
            pool,
            workspace_id,
            IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED,
        )
        .await?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatFlags {
    pub is_inbox_enabled: bool,
    pub is_direct_message_identity_enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_unregistered_flag_reads_as_disabled() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let pool = sqlx::postgres::PgPool::connect_lazy(url.as_str()).expect("pool");
        let key = format!("NUDGE_TEST_ABSENT_{}", Uuid::new_v4().simple());

        assert!(
            !is_feature_enabled(&pool, Uuid::new_v4(), &key)
                .await
                .expect("absent flag read"),
            "the reference defaults an unknown workspace flag to disabled"
        );
    }

    #[tokio::test]
    async fn a_stored_flag_row_answers_with_its_value() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let pool = sqlx::postgres::PgPool::connect_lazy(url.as_str()).expect("pool");
        let workspace_id = Uuid::new_v4();
        let key = IS_AI_CHAT_INBOX_ENABLED.to_string();

        let inserted = sqlx::query(
            "INSERT INTO core.\"featureFlag\" (key, \"workspaceId\", value) \
             VALUES ($1, $2, true) ON CONFLICT DO NOTHING",
        )
        .bind(&key)
        .bind(workspace_id)
        .execute(&pool)
        .await;

        if inserted.is_err() {
            return;
        }

        assert!(
            is_feature_enabled(&pool, workspace_id, &key)
                .await
                .expect("flag read"),
            "the flag reader must honour the stored row rather than the default"
        );

        let _ = sqlx::query("DELETE FROM core.\"featureFlag\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&pool)
            .await;
    }
}
