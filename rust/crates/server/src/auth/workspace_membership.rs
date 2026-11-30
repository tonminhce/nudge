use uuid::Uuid;

use super::error::{AuthError, AuthResult};
use super::onboarding;
use crate::metadata::cache;
use crate::state::AppState;

pub async fn add_user_to_workspace(
    state: &AppState,
    user_id: Uuid,
    user_email: &str,
    workspace_id: Uuid,
    invitation_role_id: Option<Uuid>,
    should_show_connect_account_step: bool,
) -> AuthResult<Uuid> {
    let mut transaction = state.core_pool.begin().await?;

    let workspace: Option<(Option<Uuid>, Uuid, String)> = sqlx::query_as(
        "SELECT \"defaultRoleId\", \"workspaceCustomApplicationId\", \"activationStatus\"::text \
         FROM core.\"workspace\" WHERE id = $1 AND \"deletedAt\" IS NULL FOR UPDATE",
    )
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let (default_role_id, application_id, activation_status) =
        workspace.ok_or_else(|| AuthError::workspace_not_found("Workspace not found"))?;

    let existing_membership: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"userWorkspace\" \
         WHERE \"userId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await?;

    if let Some((user_workspace_id,)) = existing_membership {
        transaction.rollback().await?;
        return Ok(user_workspace_id);
    }

    if !matches!(activation_status.as_str(), "CREATED" | "ACTIVE") {
        return Err(AuthError::forbidden(
            "Workspace is not ready to welcome new members",
        ));
    }

    let role_id = invitation_role_id
        .or(default_role_id)
        .ok_or_else(|| AuthError::forbidden("Default role not found"))?;

    let role_assignable: Option<(bool,)> = sqlx::query_as(
        "SELECT \"canBeAssignedToUsers\" FROM core.role \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(role_id)
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await?;

    if !role_assignable.is_some_and(|(assignable,)| assignable) {
        return Err(AuthError::forbidden("Role cannot be assigned to users"));
    }

    let user: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT \"firstName\", \"lastName\", locale FROM core.\"user\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await?;

    let (first_name, last_name, locale) =
        user.ok_or_else(|| AuthError::user_not_found("User not found"))?;
    let locale = locale.unwrap_or_else(|| "en".to_string());

    let user_workspace: (Uuid,) = sqlx::query_as(
        "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\", locale) \
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(workspace_id)
    .bind(&locale)
    .fetch_one(&mut *transaction)
    .await?;

    sqlx::query(
        "INSERT INTO core.\"roleTarget\" \
         (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(workspace_id)
    .bind(role_id)
    .bind(user_workspace.0)
    .bind(Uuid::new_v4())
    .bind(application_id)
    .execute(&mut *transaction)
    .await?;

    let workspace_member_schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let existing_member: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM \"{workspace_member_schema}\".\"workspaceMember\" \
         WHERE \"userId\" = $1 AND \"deletedAt\" IS NULL)"
    )))
    .bind(user_id)
    .fetch_one(&mut *transaction)
    .await?;

    if !existing_member {
        let avatar_url: Option<String> = sqlx::query_scalar(
            "SELECT \"defaultAvatarUrl\" FROM core.\"userWorkspace\" WHERE id = $1",
        )
        .bind(user_workspace.0)
        .fetch_one(&mut *transaction)
        .await?;

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{workspace_member_schema}\".\"workspaceMember\" \
             (\"nameFirstName\", \"nameLastName\", \"colorScheme\", \"uiScale\", \"openRecordIn\", \
              \"userId\", \"userEmail\", \"avatarUrl\", locale) \
             VALUES ($1, $2, 'System', 'Default', 'SIDE_PANEL', $3, $4, $5, $6)"
        )))
        .bind(first_name.unwrap_or_default())
        .bind(last_name.unwrap_or_default())
        .bind(user_id)
        .bind(user_email)
        .bind(avatar_url)
        .bind(&locale)
        .execute(&mut *transaction)
        .await?;
    }

    onboarding::set_user_pending(
        &mut transaction,
        user_id,
        workspace_id,
        onboarding::CREATE_PROFILE_PENDING,
    )
    .await?;

    if should_show_connect_account_step {
        onboarding::set_user_pending(
            &mut transaction,
            user_id,
            workspace_id,
            onboarding::CONNECT_ACCOUNT_PENDING,
        )
        .await?;
    }

    transaction.commit().await?;

    cache::invalidate_workspace_maps(state, workspace_id).await;
    cache::rebuild_access_groups_after_invalidation(state, workspace_id).await;

    Ok(user_workspace.0)
}

pub async fn ensure_workspace_member(
    state: &AppState,
    user_id: Uuid,
    user_email: &str,
    workspace_id: Uuid,
) -> AuthResult<()> {
    let workspace_member_schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let exists: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM \"{workspace_member_schema}\".\"workspaceMember\" \
         WHERE \"userId\" = $1 AND \"deletedAt\" IS NULL)"
    )))
    .bind(user_id)
    .fetch_one(&state.core_pool)
    .await?;

    if exists {
        return Ok(());
    }

    let user: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT \"firstName\", \"lastName\", locale FROM core.\"user\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .fetch_optional(&state.core_pool)
    .await?;

    let (first_name, last_name, locale) =
        user.ok_or_else(|| AuthError::user_not_found("User not found"))?;
    let locale = locale.unwrap_or_else(|| "en".to_string());

    let avatar_url: Option<String> = sqlx::query_scalar(
        "SELECT \"defaultAvatarUrl\" FROM core.\"userWorkspace\" \
         WHERE \"userId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(user_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await?
    .flatten();

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO \"{workspace_member_schema}\".\"workspaceMember\" \
         (\"nameFirstName\", \"nameLastName\", \"colorScheme\", \"uiScale\", \"openRecordIn\", \
          \"userId\", \"userEmail\", \"avatarUrl\", locale) \
         VALUES ($1, $2, 'System', 'Default', 'SIDE_PANEL', $3, $4, $5, $6)"
    )))
    .bind(first_name.unwrap_or_default())
    .bind(last_name.unwrap_or_default())
    .bind(user_id)
    .bind(user_email)
    .bind(avatar_url)
    .bind(locale)
    .execute(&state.core_pool)
    .await?;

    Ok(())
}
