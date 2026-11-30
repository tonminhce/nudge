use std::collections::HashSet;

use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::error::AuthResult;
use crate::state::AppState;

pub const CONNECT_ACCOUNT_PENDING: &str = "ONBOARDING_CONNECT_ACCOUNT_PENDING";
pub const CREATE_PROFILE_PENDING: &str = "ONBOARDING_CREATE_PROFILE_PENDING";
pub const INVITE_TEAM_PENDING: &str = "ONBOARDING_INVITE_TEAM_PENDING";

pub async fn set_user_pending(
    connection: &mut PgConnection,
    user_id: Uuid,
    workspace_id: Uuid,
    key: &str,
) -> AuthResult<()> {
    sqlx::query(
        "INSERT INTO core.\"keyValuePair\" (\"userId\", \"workspaceId\", key, value, type) \
         VALUES ($1, $2, $3, to_jsonb(true), 'USER_VARIABLE') \
         ON CONFLICT ON CONSTRAINT \"IDX_KEY_VALUE_PAIR_KEY_USER_ID_WORKSPACE_ID_UNIQUE\" \
         DO UPDATE SET value = EXCLUDED.value, \"updatedAt\" = now(), \"deletedAt\" = NULL",
    )
    .bind(user_id)
    .bind(workspace_id)
    .bind(key)
    .execute(&mut *connection)
    .await?;

    Ok(())
}

pub async fn set_workspace_pending(
    connection: &mut PgConnection,
    workspace_id: Uuid,
    key: &str,
) -> AuthResult<()> {
    sqlx::query(
        "INSERT INTO core.\"keyValuePair\" (\"workspaceId\", key, value, type) \
         VALUES ($1, $2, to_jsonb(true), 'USER_VARIABLE') \
         ON CONFLICT (key, \"workspaceId\") \
         WHERE \"userId\" IS NULL AND \"applicationId\" IS NULL \
         DO UPDATE SET value = EXCLUDED.value, \"updatedAt\" = now(), \"deletedAt\" = NULL",
    )
    .bind(workspace_id)
    .bind(key)
    .execute(&mut *connection)
    .await?;

    Ok(())
}

pub fn resolve_onboarding_status(
    activation_status: &str,
    connect_account_pending: bool,
    create_profile_pending: bool,
    invite_team_pending: bool,
) -> &'static str {
    if matches!(activation_status, "PENDING_CREATION" | "ONGOING_CREATION") {
        return "WORKSPACE_ACTIVATION";
    }

    if connect_account_pending {
        return "SYNC_EMAIL";
    }

    if create_profile_pending {
        return "PROFILE_CREATION";
    }

    if invite_team_pending {
        return "INVITE_TEAM";
    }

    "COMPLETED"
}

pub async fn onboarding_status(
    state: &AppState,
    user_id: Uuid,
    workspace_id: Uuid,
) -> AuthResult<Option<&'static str>> {
    let activation_status: Option<(String,)> = sqlx::query_as(
        "SELECT \"activationStatus\"::text FROM core.\"workspace\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await?;

    let Some((activation_status,)) = activation_status else {
        return Ok(None);
    };

    let rows = sqlx::query(
        "SELECT key, value FROM core.\"keyValuePair\" \
         WHERE type::text = 'USER_VARIABLE' AND \"deletedAt\" IS NULL \
           AND \"workspaceId\" = $2 AND (\"userId\" = $1 OR \"userId\" IS NULL)",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_all(&state.core_pool)
    .await?;

    let pending = rows
        .into_iter()
        .filter_map(|row| {
            let key: String = row.try_get("key").ok()?;
            let value: Option<serde_json::Value> = row.try_get("value").ok()?;
            value
                .and_then(|value| value.as_bool().filter(|enabled| *enabled))
                .map(|_| key)
        })
        .collect::<HashSet<_>>();

    Ok(Some(resolve_onboarding_status(
        &activation_status,
        pending.contains(CONNECT_ACCOUNT_PENDING),
        pending.contains(CREATE_PROFILE_PENDING),
        pending.contains(INVITE_TEAM_PENDING),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_activation_precedes_onboarding_steps() {
        assert_eq!(
            resolve_onboarding_status("PENDING_CREATION", true, true, true),
            "WORKSPACE_ACTIVATION"
        );
        assert_eq!(
            resolve_onboarding_status("ONGOING_CREATION", false, false, false),
            "WORKSPACE_ACTIVATION"
        );
    }

    #[test]
    fn onboarding_steps_follow_upstream_priority() {
        assert_eq!(
            resolve_onboarding_status("CREATED", true, true, true),
            "SYNC_EMAIL"
        );
        assert_eq!(
            resolve_onboarding_status("ACTIVE", false, true, true),
            "PROFILE_CREATION"
        );
        assert_eq!(
            resolve_onboarding_status("CREATED", false, false, true),
            "INVITE_TEAM"
        );
        assert_eq!(
            resolve_onboarding_status("CREATED", false, false, false),
            "COMPLETED"
        );
    }
}
