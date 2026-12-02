#![allow(dead_code)]

use std::collections::BTreeSet;

use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::load_flat_maps;
use crate::permissions::records_permissions_for_auth;
use crate::permissions::user_workspace_permissions_for_auth;
use crate::permissions::ObjectRecordsOperationType;
use crate::query::runner::accessible_record_ids;
use crate::query::runner::base::RunnerSchema;
use crate::state::AppState;

use super::errors;

pub const AGENT_CHAT_THREAD_UNIVERSAL_IDENTIFIER: &str = "fab0fff8-0c90-4116-9bb0-7dbc07392633";
pub const AGENT_CHAT_THREAD_PARTICIPANT_UNIVERSAL_IDENTIFIER: &str =
    "a043622a-48ef-426f-b55d-3fdcf4ae52f2";
pub const AGENT_CHAT_THREAD_TABLE: &str = "agentChatThread";
pub const RECORD_SHARE_TABLE: &str = "recordShare";
pub const AI_PERMISSION_FLAG: &str = "AI";

const READ_LEVELS: &[&str] = &["READ", "READ_WRITE", "FULL"];
const EDIT_LEVELS: &[&str] = &["READ_WRITE", "FULL"];
const FULL_LEVELS: &[&str] = &["FULL"];
const NO_LEVELS: &[&str] = &[];

const ROLE_TARGET_QUERY: &str = "SELECT \"roleId\" FROM core.\"roleTarget\" \
     WHERE \"workspaceId\" = $1 AND \"userWorkspaceId\" = $2";

const USER_WORKSPACE_QUERY: &str = "SELECT id FROM core.\"userWorkspace\" \
     WHERE \"userId\" = $1 AND \"workspaceId\" = $2";

pub fn share_access_levels(operation: ObjectRecordsOperationType) -> &'static [&'static str] {
    match operation {
        ObjectRecordsOperationType::Read => READ_LEVELS,
        ObjectRecordsOperationType::Update => EDIT_LEVELS,
        ObjectRecordsOperationType::SoftDelete | ObjectRecordsOperationType::Destroy => FULL_LEVELS,
        ObjectRecordsOperationType::Create => NO_LEVELS,
    }
}

pub fn share_permission_action(operation: ObjectRecordsOperationType) -> &'static str {
    match operation {
        ObjectRecordsOperationType::Read => "canReadObjectRecords",
        ObjectRecordsOperationType::Create => "canCreateObjectRecords",
        ObjectRecordsOperationType::Update => "canUpdateObjectRecords",
        ObjectRecordsOperationType::SoftDelete => "canSoftDeleteObjectRecords",
        ObjectRecordsOperationType::Destroy => "canDestroyObjectRecords",
    }
}

pub fn object_action_is_disabled(actions: &Option<serde_json::Value>, action: &str) -> bool {
    actions
        .as_ref()
        .and_then(serde_json::Value::as_array)
        .is_some_and(|list| list.iter().any(|value| value.as_str() == Some(action)))
}

async fn caller_has_ai_flag(state: &AppState, auth: &AuthContext) -> Result<bool, GraphQlError> {
    let payload = match user_workspace_permissions_for_auth(state, auth).await {
        Ok(Some(payload)) => payload,
        Ok(None) => return Ok(false),
        Err(error) if collapses_into_thread_not_found(&error) => return Ok(false),
        Err(error) => return Err(GraphQlError::from(error)),
    };
    Ok(payload
        .get("permissionFlags")
        .and_then(|flags| flags.get(AI_PERMISSION_FLAG))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false))
}

pub async fn assert_caller_has_ai_flag(
    state: &AppState,
    auth: &AuthContext,
) -> Result<(), GraphQlError> {
    if caller_has_ai_flag(state, auth).await? {
        Ok(())
    } else {
        Err(errors::permission_flag_denied())
    }
}

pub async fn thread_object_metadata_id(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let maps = load_flat_maps(state, workspace_id)
        .await
        .map_err(|error| GraphQlError::internal(error.message))?;

    Ok(maps
        .object_metadata_maps
        .by_universal_identifier
        .get(AGENT_CHAT_THREAD_UNIVERSAL_IDENTIFIER)
        .map(|object| object.id))
}

pub fn dedup_preserving_order(ids: &[Uuid]) -> Vec<Uuid> {
    let mut seen = BTreeSet::new();
    ids.iter()
        .copied()
        .filter(|id| seen.insert(id.as_hyphenated().to_string()))
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadGrantVerdict {
    pub role_leg: BTreeSet<Uuid>,
    pub share_leg: BTreeSet<Uuid>,
}

impl ThreadGrantVerdict {
    pub fn granted(&self) -> BTreeSet<Uuid> {
        self.role_leg.union(&self.share_leg).copied().collect()
    }
}

fn collapses_into_thread_not_found(error: &crate::permissions::PermissionError) -> bool {
    matches!(
        error.code.as_str(),
        "PERMISSION_DENIED" | "NO_AUTHENTICATION_CONTEXT" | "USER_WORKSPACE_NOT_FOUND"
    )
}

async fn caller_user_workspace_id(
    pool: &PgPool,
    auth: &AuthContext,
    workspace_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    if let Some(user_workspace_id) = auth.user_workspace_id {
        return Ok(Some(user_workspace_id));
    }
    let Some(user_id) = auth.user_id else {
        return Ok(None);
    };
    let row: Option<(Uuid,)> = sqlx::query_as(USER_WORKSPACE_QUERY)
        .bind(user_id)
        .bind(workspace_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(row.map(|(id,)| id))
}

async fn caller_role_ids(
    pool: &PgPool,
    workspace_id: Uuid,
    user_workspace_id: Uuid,
) -> Result<Vec<Uuid>, GraphQlError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(ROLE_TARGET_QUERY)
        .bind(workspace_id)
        .bind(user_workspace_id)
        .fetch_all(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(rows.into_iter().map(|(role_id,)| role_id).collect())
}

pub async fn caller_share_principal_ids(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Vec<Uuid>, GraphQlError> {
    let Some(workspace_id) = auth.workspace_id else {
        return Ok(Vec::new());
    };
    let mut principals = Vec::new();
    if let Some(workspace_member_id) = auth.workspace_member_id {
        principals.push(workspace_member_id);
    }
    if let Some(user_workspace_id) =
        caller_user_workspace_id(&state.core_pool, auth, workspace_id).await?
    {
        let role_ids = caller_role_ids(&state.core_pool, workspace_id, user_workspace_id).await?;
        principals.extend(role_ids);
    }
    Ok(dedup_preserving_order(&principals))
}

async fn public_thread_ids(
    pool: &PgPool,
    schema_name: &str,
    thread_ids: &[Uuid],
) -> Result<BTreeSet<Uuid>, GraphQlError> {
    let rows: Vec<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM \"{schema_name}\".\"{AGENT_CHAT_THREAD_TABLE}\" \
         WHERE id = ANY($1) AND \"_isPrivate\" = FALSE"
    )))
    .bind(thread_ids)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

async fn shared_thread_ids(
    pool: &PgPool,
    schema_name: &str,
    object_metadata_id: Uuid,
    principals: &[Uuid],
    levels: &[&str],
    thread_ids: &[Uuid],
) -> Result<BTreeSet<Uuid>, GraphQlError> {
    if principals.is_empty() || levels.is_empty() {
        return Ok(BTreeSet::new());
    }
    let rows: Vec<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT \"recordId\" FROM \"{schema_name}\".\"{RECORD_SHARE_TABLE}\" \
         WHERE \"objectMetadataId\" = $1 AND \"principalId\" = ANY($2) \
           AND \"accessLevel\"::text = ANY($3) AND \"deletedAt\" IS NULL \
           AND \"recordId\" = ANY($4)"
    )))
    .bind(object_metadata_id)
    .bind(principals)
    .bind(
        levels
            .iter()
            .map(|level| level.to_string())
            .collect::<Vec<_>>(),
    )
    .bind(thread_ids)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(rows.into_iter().map(|(record_id,)| record_id).collect())
}

async fn role_leg_thread_ids(
    state: &AppState,
    auth: &AuthContext,
    operation: ObjectRecordsOperationType,
    thread_ids: &[Uuid],
) -> Result<BTreeSet<Uuid>, GraphQlError> {
    let Some(workspace_id) = auth.workspace_id else {
        return Ok(BTreeSet::new());
    };
    let maps = load_flat_maps(state, workspace_id)
        .await
        .map_err(|error| GraphQlError::internal(error.message))?;
    let objects = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .cloned()
        .collect::<Vec<_>>();
    let permissions = match records_permissions_for_auth(state, auth).await {
        Ok(Some(permissions)) => permissions,
        Ok(None) => return Ok(BTreeSet::new()),
        Err(error) if collapses_into_thread_not_found(&error) => return Ok(BTreeSet::new()),
        Err(error) => return Err(GraphQlError::from(error)),
    };
    let schema = RunnerSchema::build_for_rest_with_permissions(
        &workspace_id,
        &objects,
        &maps.field_metadata_maps,
        &maps.index_metadata_maps,
        permissions,
        auth.workspace_member_id,
    )
    .map_err(|error| GraphQlError::internal(error.message()))?;
    let hits = accessible_record_ids(
        &state.core_pool,
        &schema,
        AGENT_CHAT_THREAD_TABLE,
        thread_ids,
        operation,
    )
    .await
    .map_err(|error| GraphQlError::internal(error.message()))?;
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let public_ids = public_thread_ids(&state.core_pool, &schema_name, thread_ids).await?;
    Ok(hits
        .into_iter()
        .filter(|id| public_ids.contains(id))
        .collect())
}

pub async fn thread_grant_verdict(
    state: &AppState,
    auth: &AuthContext,
    operation: ObjectRecordsOperationType,
    thread_ids: &[Uuid],
) -> Result<ThreadGrantVerdict, GraphQlError> {
    let mut verdict = ThreadGrantVerdict::default();
    assert_caller_has_ai_flag(state, auth).await?;
    if thread_ids.is_empty() {
        return Ok(verdict);
    }
    let Some(workspace_id) = auth.workspace_id else {
        return Ok(verdict);
    };
    let maps = load_flat_maps(state, workspace_id)
        .await
        .map_err(|error| GraphQlError::internal(error.message))?;
    let Some(object) = maps
        .object_metadata_maps
        .by_universal_identifier
        .get(AGENT_CHAT_THREAD_UNIVERSAL_IDENTIFIER)
    else {
        return Ok(verdict);
    };
    let object_metadata_id = object.id;
    let owns_object = auth
        .application
        .as_ref()
        .is_some_and(|application| application.application_id == object.application_id);
    let share_action = share_permission_action(operation);
    if !owns_object
        && object_action_is_disabled(&object.disabled_object_permission_actions, share_action)
    {
        return Ok(verdict);
    }
    verdict.role_leg = role_leg_thread_ids(state, auth, operation, thread_ids).await?;
    let principals = caller_share_principal_ids(state, auth).await?;
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    verdict.share_leg = shared_thread_ids(
        &state.core_pool,
        &schema_name,
        object_metadata_id,
        &principals,
        share_access_levels(operation),
        thread_ids,
    )
    .await?;
    Ok(verdict)
}

pub async fn assert_thread_operation_allowed(
    state: &AppState,
    auth: &AuthContext,
    thread_id: Uuid,
    operation: ObjectRecordsOperationType,
) -> Result<(), GraphQlError> {
    let verdict =
        thread_grant_verdict(state, auth, operation, std::slice::from_ref(&thread_id)).await?;
    if verdict.granted().contains(&thread_id) {
        return Ok(());
    }
    Err(errors::thread_not_found())
}

pub async fn assert_thread_readable(
    state: &AppState,
    auth: &AuthContext,
    thread_id: Uuid,
) -> Result<(), GraphQlError> {
    assert_thread_operation_allowed(state, auth, thread_id, ObjectRecordsOperationType::Read).await
}

pub async fn assert_thread_writable(
    state: &AppState,
    auth: &AuthContext,
    thread_id: Uuid,
) -> Result<(), GraphQlError> {
    assert_thread_operation_allowed(state, auth, thread_id, ObjectRecordsOperationType::Update)
        .await
}

pub async fn filter_readable_thread_ids(
    state: &AppState,
    auth: &AuthContext,
    thread_ids: &[Uuid],
) -> Result<Vec<Uuid>, GraphQlError> {
    let verdict =
        thread_grant_verdict(state, auth, ObjectRecordsOperationType::Read, thread_ids).await?;
    let granted = verdict.granted();
    Ok(thread_ids
        .iter()
        .copied()
        .filter(|id| granted.contains(id))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn share_levels_follow_the_reference_operation_table() {
        assert_eq!(
            share_access_levels(ObjectRecordsOperationType::Read),
            ["READ", "READ_WRITE", "FULL"]
        );
        assert_eq!(
            share_access_levels(ObjectRecordsOperationType::Update),
            ["READ_WRITE", "FULL"]
        );
        assert_eq!(
            share_access_levels(ObjectRecordsOperationType::SoftDelete),
            ["FULL"]
        );
        assert_eq!(
            share_access_levels(ObjectRecordsOperationType::Destroy),
            ["FULL"]
        );
        assert!(share_access_levels(ObjectRecordsOperationType::Create).is_empty());
    }

    #[test]
    fn every_operation_maps_to_the_reference_object_action() {
        assert_eq!(
            share_permission_action(ObjectRecordsOperationType::Read),
            "canReadObjectRecords"
        );
        assert_eq!(
            share_permission_action(ObjectRecordsOperationType::Update),
            "canUpdateObjectRecords"
        );
        assert_eq!(
            share_permission_action(ObjectRecordsOperationType::SoftDelete),
            "canSoftDeleteObjectRecords"
        );
        assert_eq!(
            share_permission_action(ObjectRecordsOperationType::Destroy),
            "canDestroyObjectRecords"
        );
        assert_eq!(
            share_permission_action(ObjectRecordsOperationType::Create),
            "canCreateObjectRecords"
        );
    }

    #[test]
    fn a_disabled_object_action_closes_both_legs() {
        let actions = json!(["canUpdateObjectRecords"]);
        assert!(object_action_is_disabled(
            &Some(actions.clone()),
            "canUpdateObjectRecords"
        ));
        assert!(!object_action_is_disabled(
            &Some(actions),
            "canReadObjectRecords"
        ));
        assert!(!object_action_is_disabled(&None, "canReadObjectRecords"));
    }

    #[test]
    fn principals_keep_member_first_order_and_drop_duplicates() {
        let member = Uuid::new_v4();
        let role = Uuid::new_v4();
        let principals = dedup_preserving_order(&[member, role, member, role]);
        assert_eq!(principals, vec![member, role]);
    }

    #[test]
    fn the_verdict_unions_the_legs_without_losing_either_provenance() {
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let verdict = ThreadGrantVerdict {
            role_leg: [first].into_iter().collect(),
            share_leg: [second].into_iter().collect(),
        };
        assert_eq!(verdict.granted().len(), 2);
        assert!(verdict.granted().contains(&first));
        assert!(verdict.granted().contains(&second));
    }
}

#[cfg(test)]
pub(crate) mod db_tests {
    use super::*;
    use crate::auth::jwt_service::TokenType;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    pub(crate) struct Caller {
        pub(crate) user_id: Uuid,
        pub(crate) user_workspace_id: Uuid,
        pub(crate) workspace_member_id: Uuid,
    }

    pub(crate) async fn seed_member_row(seeded: &SeededWorkspace, member_id: Uuid, user_id: Uuid) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{}\".\"workspaceMember\" (id, \"userId\") \
             VALUES ($1, $2) ON CONFLICT (id) DO NOTHING",
            seeded.schema_name
        )))
        .bind(member_id)
        .bind(user_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting a workspace member row");
    }

    pub(crate) async fn fresh_member(seeded: &SeededWorkspace) -> Uuid {
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("ai-member-{}@example.test", user_id.simple()))
            .execute(&seeded.state.core_pool)
            .await
            .expect("inserting a member user");
        let member_id = Uuid::new_v4();
        seed_member_row(seeded, member_id, user_id).await;
        member_id
    }

    pub(crate) async fn seed_caller(
        seeded: &SeededWorkspace,
        role_id: Uuid,
        application_id: Uuid,
    ) -> Caller {
        let pool = &seeded.state.core_pool;
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("ai-access-{}@example.test", user_id.simple()))
            .execute(pool)
            .await
            .expect("inserting ai access user");
        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(seeded.workspace_id)
        .fetch_one(pool)
        .await
        .expect("inserting ai access membership");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(pool)
        .await
        .expect("inserting ai access role target");
        let workspace_member_id = Uuid::new_v4();
        seed_member_row(seeded, workspace_member_id, user_id).await;
        Caller {
            user_id,
            user_workspace_id,
            workspace_member_id,
        }
    }

    pub(crate) fn auth(seeded: &SeededWorkspace, caller: &Caller) -> AuthContext {
        AuthContext {
            token_type: TokenType::Access,
            user_id: Some(caller.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(caller.user_workspace_id),
            workspace_member_id: Some(caller.workspace_member_id),
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    pub(crate) async fn fixture_role(seeded: &SeededWorkspace) -> (Uuid, Uuid) {
        let (role_id, application_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT id, \"applicationId\" FROM core.role \
             WHERE \"workspaceId\" = $1 AND label = $2 LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .bind("Member")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading the fixture member role");
        (role_id, application_id)
    }

    pub(crate) async fn thread_object_id(seeded: &SeededWorkspace) -> Uuid {
        let object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind(AGENT_CHAT_THREAD_TABLE)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading the agentChatThread object metadata");
        object_id
    }

    pub(crate) async fn grant_ai_flag(
        seeded: &SeededWorkspace,
        role_id: Uuid,
        application_id: Uuid,
    ) {
        let pool = &seeded.state.core_pool;
        let flag_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \"permissionType\") \
             VALUES ($1, $2, $3, $4, 'AI', 'AI', 'USER_PROFILE')",
        )
        .bind(flag_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .execute(pool)
        .await
        .expect("inserting the AI flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (\"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(role_id)
        .bind(seeded.workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(flag_id)
        .execute(pool)
        .await
        .expect("granting the AI flag to the role");
    }

    pub(crate) async fn grant_object_operations(
        seeded: &SeededWorkspace,
        role_id: Uuid,
        application_id: Uuid,
        object_id: Uuid,
        can_read: bool,
        can_update: bool,
    ) {
        sqlx::query(
            "INSERT INTO core.\"objectPermission\" \
             (id, \"universalIdentifier\", \"roleId\", \"objectMetadataId\", \"workspaceId\", \
              \"applicationId\", \"canReadObjectRecords\", \"canUpdateObjectRecords\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(object_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(can_read)
        .bind(can_update)
        .execute(&seeded.state.core_pool)
        .await
        .expect("granting chat object operations");
    }

    pub(crate) async fn insert_thread(
        seeded: &SeededWorkspace,
        thread_id: Uuid,
        owner_member_id: Option<Uuid>,
        is_private: bool,
    ) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{}\".\"{AGENT_CHAT_THREAD_TABLE}\" \
             (id, \"workspaceMemberId\", \"_isPrivate\") VALUES ($1, $2, $3)",
            seeded.schema_name
        )))
        .bind(thread_id)
        .bind(owner_member_id)
        .bind(is_private)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting a chat thread");
    }

    pub(crate) async fn insert_share(
        seeded: &SeededWorkspace,
        thread_id: Uuid,
        object_id: Uuid,
        principal_id: Uuid,
        access_level: &str,
        row_cause: &str,
    ) {
        let schema = &seeded.schema_name;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{schema}\".\"{RECORD_SHARE_TABLE}\" \
             (\"recordId\", \"objectMetadataId\", \"principalId\", \"principalType\", \
              \"accessLevel\", \"rowCause\", \"sourceId\") \
             VALUES ($1, $2, $3, $4::\"{schema}\".\"recordShare_principalType_enum\", \
                     $5::\"{schema}\".\"recordShare_accessLevel_enum\", \
                     $6::\"{schema}\".\"recordShare_rowCause_enum\", $7)"
        )))
        .bind(thread_id)
        .bind(object_id)
        .bind(principal_id)
        .bind("WORKSPACE_MEMBER")
        .bind(access_level)
        .bind(row_cause)
        .bind(thread_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting a chat thread share");
    }

    pub(crate) fn refresh_permissions(seeded: &SeededWorkspace) {
        seeded
            .state
            .permission_cache
            .invalidate_workspace(seeded.workspace_id);
    }

    #[tokio::test]
    async fn the_role_leg_needs_the_ai_flag_and_skips_private_threads() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded ai access workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let caller = seed_caller(&seeded, role_id, application_id).await;
        let auth = auth(&seeded, &caller);
        let public_thread = Uuid::new_v4();
        let private_thread = Uuid::new_v4();
        insert_thread(
            &seeded,
            public_thread,
            Some(caller.workspace_member_id),
            false,
        )
        .await;
        insert_thread(
            &seeded,
            private_thread,
            Some(caller.workspace_member_id),
            true,
        )
        .await;

        let denied = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Read,
            &[public_thread, private_thread],
        )
        .await
        .expect_err("the guard refuses a caller without the ai flag");
        assert_eq!(denied.code, crate::metadata::api::errors::FORBIDDEN);
        assert_eq!(errors::ai_code(&denied), Some(errors::PERMISSION_DENIED));
        assert_eq!(denied.message, errors::PERMISSION_DENIED_MESSAGE);
        assert_eq!(
            denied
                .extensions
                .get("userFriendlyMessage")
                .and_then(serde_json::Value::as_str),
            Some(errors::PERMISSION_DENIED_FRIENDLY)
        );
        assert_eq!(
            errors::extension_keys(&denied).join(","),
            "code,subCode,userFriendlyMessage"
        );
        let unknown_thread = Uuid::new_v4();
        let guard_precedes_the_row_lookup =
            assert_thread_readable(&seeded.state, &auth, unknown_thread)
                .await
                .expect_err("the guard refuses before the thread is looked up");
        assert_eq!(
            errors::ai_code(&guard_precedes_the_row_lookup),
            Some(errors::PERMISSION_DENIED)
        );

        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, true, true).await;
        refresh_permissions(&seeded);

        let granted = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Read,
            &[public_thread, private_thread],
        )
        .await
        .expect("verdict with the ai flag");
        assert_eq!(granted.role_leg, [public_thread].into_iter().collect());
        assert!(granted.share_leg.is_empty());
        let error = assert_thread_readable(&seeded.state, &auth, private_thread)
            .await
            .expect_err("a private thread stays out of the role leg");
        assert_eq!(errors::ai_code(&error), Some(errors::THREAD_NOT_FOUND));
        assert!(errors::is_thread_not_found(&error));
        assert_thread_readable(&seeded.state, &auth, public_thread)
            .await
            .expect("the public thread is readable through the role leg");
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_record_share_reaches_a_thread_the_role_cannot_see() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded ai share workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let caller = seed_caller(&seeded, role_id, application_id).await;
        let auth = auth(&seeded, &caller);
        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, false, false).await;
        refresh_permissions(&seeded);
        let thread = Uuid::new_v4();
        let foreign_owner = fresh_member(&seeded).await;
        insert_thread(&seeded, thread, Some(foreign_owner), true).await;

        let denied = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Update,
            &[thread],
        )
        .await
        .expect("verdict before the share");
        assert!(denied.granted().is_empty());

        insert_share(
            &seeded,
            thread,
            object_id,
            caller.workspace_member_id,
            "READ",
            "MANUAL",
        )
        .await;
        let read_only = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Update,
            &[thread],
        )
        .await
        .expect("verdict with a read share");
        assert!(
            read_only.share_leg.is_empty(),
            "the update level set excludes a READ share"
        );
        assert!(read_only.role_leg.is_empty());
        let error = assert_thread_writable(&seeded.state, &auth, thread)
            .await
            .expect_err("a READ share does not answer an update");
        assert_eq!(errors::ai_code(&error), Some(errors::THREAD_NOT_FOUND));
        assert!(errors::is_thread_not_found(&error));
        let readable = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Read,
            &[thread],
        )
        .await
        .expect("verdict for a read operation");
        assert!(
            readable.share_leg.contains(&thread),
            "the read level set includes a READ share"
        );
        assert_thread_readable(&seeded.state, &auth, thread)
            .await
            .expect("the READ share answers a read");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"{RECORD_SHARE_TABLE}\" SET \"accessLevel\" = 'READ_WRITE'",
            seeded.schema_name
        )))
        .execute(&seeded.state.core_pool)
        .await
        .expect("raising the share to READ_WRITE");
        assert_thread_writable(&seeded.state, &auth, thread)
            .await
            .expect("a READ_WRITE share answers an update");
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_owner_of_a_private_thread_needs_the_owner_share() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded ai owner workspace");
        let (role_id, application_id) = fixture_role(&seeded).await;
        let object_id = thread_object_id(&seeded).await;
        let caller = seed_caller(&seeded, role_id, application_id).await;
        let auth = auth(&seeded, &caller);
        grant_ai_flag(&seeded, role_id, application_id).await;
        grant_object_operations(&seeded, role_id, application_id, object_id, true, true).await;
        refresh_permissions(&seeded);
        let thread = Uuid::new_v4();
        insert_thread(&seeded, thread, Some(caller.workspace_member_id), true).await;

        let unowned = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Read,
            &[thread],
        )
        .await
        .expect("verdict for an owner without a share row");
        assert!(
            unowned.granted().is_empty(),
            "ownership alone must not grant a private thread"
        );

        insert_share(
            &seeded,
            thread,
            object_id,
            caller.workspace_member_id,
            "FULL",
            "OWNER",
        )
        .await;
        let owned = thread_grant_verdict(
            &seeded.state,
            &auth,
            ObjectRecordsOperationType::Read,
            &[thread],
        )
        .await
        .expect("verdict with the owner share");
        assert!(owned.share_leg.contains(&thread));
        assert_thread_readable(&seeded.state, &auth, thread)
            .await
            .expect("the owner share answers the read");
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }
}
