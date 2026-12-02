use std::collections::HashMap;

use sqlx::{PgConnection, Row};
use uuid::Uuid;

use super::error::AuthResult;
use crate::state::AppState;

pub const CONNECT_ACCOUNT_PENDING: &str = "ONBOARDING_CONNECT_ACCOUNT_PENDING";
pub const CREATE_PROFILE_PENDING: &str = "ONBOARDING_CREATE_PROFILE_PENDING";
pub const INVITE_TEAM_PENDING: &str = "ONBOARDING_INVITE_TEAM_PENDING";
pub const REVERSIBLE_STEP_HISTORY: &str = "ONBOARDING_REVERSIBLE_STEP_HISTORY";

#[derive(Debug, Clone)]
pub struct UserVariableRow {
    pub key: String,
    pub value: Option<serde_json::Value>,
    pub user_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
}

pub fn merge_user_variables(
    rows: impl IntoIterator<Item = UserVariableRow>,
) -> HashMap<String, serde_json::Value> {
    let mut workspace_variables = HashMap::new();
    let mut user_variables = HashMap::new();
    let mut workspace_user_variables = HashMap::new();

    for row in rows {
        let target = match (row.user_id.is_some(), row.workspace_id.is_some()) {
            (false, true) => &mut workspace_variables,
            (true, false) => &mut user_variables,
            (true, true) => &mut workspace_user_variables,
            (false, false) => continue,
        };

        target.insert(row.key, row.value.unwrap_or(serde_json::Value::Null));
    }

    workspace_variables.extend(user_variables);
    workspace_variables.extend(workspace_user_variables);
    workspace_variables
}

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

pub async fn user_variables(
    state: &AppState,
    user_id: Uuid,
    workspace_id: Uuid,
) -> AuthResult<HashMap<String, serde_json::Value>> {
    let rows = sqlx::query(
        "SELECT key, value, \"userId\", \"workspaceId\" FROM core.\"keyValuePair\" \
         WHERE type::text = 'USER_VARIABLE' AND \"deletedAt\" IS NULL \
           AND ((\"workspaceId\" = $2 AND \"userId\" IS NULL) \
             OR (\"workspaceId\" IS NULL AND \"userId\" = $1) \
             OR (\"workspaceId\" = $2 AND \"userId\" = $1))",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_all(&state.core_pool)
    .await?;

    Ok(merge_user_variables(rows.into_iter().filter_map(|row| {
        let key: String = row.try_get("key").ok()?;
        let value: Option<serde_json::Value> = row.try_get("value").ok()?;
        let user_id: Option<Uuid> = row.try_get("userId").ok()?;
        let workspace_id: Option<Uuid> = row.try_get("workspaceId").ok()?;
        Some(UserVariableRow {
            key,
            value,
            user_id,
            workspace_id,
        })
    })))
}

pub fn previous_onboarding_status(
    variables: &HashMap<String, serde_json::Value>,
) -> Option<String> {
    variables
        .get(REVERSIBLE_STEP_HISTORY)
        .and_then(serde_json::Value::as_array)
        .and_then(|steps| steps.last())
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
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

    let merged = user_variables(state, user_id, workspace_id).await?;

    Ok(Some(resolve_onboarding_status(
        &activation_status,
        variable_is_true(&merged, CONNECT_ACCOUNT_PENDING),
        variable_is_true(&merged, CREATE_PROFILE_PENDING),
        variable_is_true(&merged, INVITE_TEAM_PENDING),
    )))
}

fn variable_is_true(variables: &HashMap<String, serde_json::Value>, key: &str) -> bool {
    variables.get(key).and_then(serde_json::Value::as_bool) == Some(true)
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

    #[test]
    fn workspace_user_variables_override_user_global_and_workspace_variables() {
        let user_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let rows = [
            UserVariableRow {
                key: CONNECT_ACCOUNT_PENDING.to_string(),
                value: Some(serde_json::json!(true)),
                user_id: None,
                workspace_id: Some(workspace_id),
            },
            UserVariableRow {
                key: CONNECT_ACCOUNT_PENDING.to_string(),
                value: Some(serde_json::json!(false)),
                user_id: Some(user_id),
                workspace_id: None,
            },
            UserVariableRow {
                key: CONNECT_ACCOUNT_PENDING.to_string(),
                value: Some(serde_json::json!(true)),
                user_id: Some(user_id),
                workspace_id: Some(workspace_id),
            },
        ];

        let merged = merge_user_variables(rows);

        assert!(variable_is_true(&merged, CONNECT_ACCOUNT_PENDING));
    }

    #[test]
    fn user_global_variables_override_workspace_variables_when_no_workspace_user_value_exists() {
        let user_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let rows = [
            UserVariableRow {
                key: CONNECT_ACCOUNT_PENDING.to_string(),
                value: Some(serde_json::json!(true)),
                user_id: None,
                workspace_id: Some(workspace_id),
            },
            UserVariableRow {
                key: CONNECT_ACCOUNT_PENDING.to_string(),
                value: Some(serde_json::json!(false)),
                user_id: Some(user_id),
                workspace_id: None,
            },
        ];

        let merged = merge_user_variables(rows);

        assert!(!variable_is_true(&merged, CONNECT_ACCOUNT_PENDING));
    }
}
