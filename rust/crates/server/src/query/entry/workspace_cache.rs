use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::RwLock;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::query::entry::schema::WorkspaceSchema;
use crate::query::runner::base::RunnerBlueprint;
use crate::query::runner::base::RunnerSchema;
use crate::query::runner::base::RunnerValidationMetadata;
use crate::state::AppState;

const MAX_CACHED_WORKSPACES: usize = 64;
const ENTRY_TTL_SECS: u64 = 1800;

const TOKEN_TARGETS: [(&str, &str); 9] = [
    ("objectMetadata", "\"workspaceId\""),
    ("fieldMetadata", "\"workspaceId\""),
    ("indexMetadata", "\"workspaceId\""),
    ("indexFieldMetadata", "\"workspaceId\""),
    ("fieldMetadataOption", "\"workspaceId\""),
    ("searchFieldMetadata", "\"workspaceId\""),
    ("validationRule", "\"workspaceId\""),
    ("application", "\"workspaceId\""),
    ("workspace", "id"),
];

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
struct MetadataToken {
    parts: Vec<(i64, i64)>,
}

pub struct CachedWorkspace {
    token: MetadataToken,
    maps: Arc<FlatWorkspaceMaps>,
    schema: Arc<WorkspaceSchema>,
    blueprint: Arc<RunnerBlueprint>,
    checked_at: AtomicU64,
}

impl CachedWorkspace {
    pub fn maps(&self) -> &FlatWorkspaceMaps {
        &self.maps
    }

    pub fn schema(&self) -> &WorkspaceSchema {
        &self.schema
    }

    pub fn blueprint(&self) -> Arc<RunnerBlueprint> {
        self.blueprint.clone()
    }

    fn touch(&self) {
        self.checked_at.store(now_secs(), Ordering::Relaxed);
    }
}

fn cache() -> &'static RwLock<HashMap<Uuid, Arc<CachedWorkspace>>> {
    static CACHE: OnceLock<RwLock<HashMap<Uuid, Arc<CachedWorkspace>>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn token_sql() -> String {
    TOKEN_TARGETS
        .iter()
        .map(|(table, scope)| {
            format!(
                "SELECT count(*)::bigint, \
                 coalesce((extract(epoch FROM max(\"updatedAt\")) * 1000)::bigint, 0) \
                 FROM core.\"{table}\" WHERE {scope} = $1"
            )
        })
        .collect::<Vec<_>>()
        .join(" UNION ALL ")
}

async fn read_token(state: &AppState, workspace_id: Uuid) -> Result<MetadataToken, GraphQlError> {
    let rows: Vec<(i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(token_sql()))
        .bind(workspace_id)
        .fetch_all(&state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if rows.len() != TOKEN_TARGETS.len() {
        return Err(GraphQlError::internal(
            "Workspace metadata version could not be read",
        ));
    }

    Ok(MetadataToken { parts: rows })
}

fn assemble(
    workspace_id: Uuid,
    maps: Arc<FlatWorkspaceMaps>,
    token: MetadataToken,
) -> Result<Arc<CachedWorkspace>, GraphQlError> {
    let schema = Arc::new(WorkspaceSchema::build(&maps));
    let blueprint = RunnerSchema::build_blueprint(
        &workspace_id,
        schema.objects(),
        &maps.field_metadata_maps,
        &maps.index_metadata_maps,
        RunnerValidationMetadata {
            validation_rules: &maps.validation_rules,
            field_options: &maps.field_metadata_option_maps,
            workspace_custom_application_universal_identifier: maps
                .workspace_custom_application_universal_identifier
                .as_deref(),
        },
    )
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Arc::new(CachedWorkspace {
        token,
        maps,
        schema,
        blueprint,
        checked_at: AtomicU64::new(now_secs()),
    }))
}

async fn build(
    state: &AppState,
    workspace_id: Uuid,
    token: MetadataToken,
) -> Result<Arc<CachedWorkspace>, GraphQlError> {
    let entry = assemble(
        workspace_id,
        Arc::new(load_flat_maps(state, workspace_id).await?),
        token,
    )?;

    let mut guard = match cache().write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };

    if guard.len() >= MAX_CACHED_WORKSPACES {
        let cutoff = now_secs().saturating_sub(ENTRY_TTL_SECS);

        guard.retain(|_, existing| existing.checked_at.load(Ordering::Relaxed) > cutoff);

        if guard.len() >= MAX_CACHED_WORKSPACES {
            guard.clear();
        }
    }

    entry.touch();
    guard.insert(workspace_id, entry.clone());

    Ok(entry)
}

pub async fn cached_workspace(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<Arc<CachedWorkspace>, GraphQlError> {
    let token = read_token(state, workspace_id).await?;
    let existing = cache().read().ok().and_then(|guard| {
        guard
            .get(&workspace_id)
            .filter(|entry| entry.token == token)
            .cloned()
    });

    if let Some(existing) = existing {
        existing.touch();
        return Ok(existing);
    }

    build(state, workspace_id, token).await
}

pub fn invalidate(workspace_id: &Uuid) {
    if let Ok(mut guard) = cache().write() {
        guard.remove(workspace_id);
    }
}

#[cfg(test)]
pub(crate) fn entry_for_tests(
    workspace_id: Uuid,
    maps: FlatWorkspaceMaps,
) -> Result<Arc<CachedWorkspace>, GraphQlError> {
    assemble(
        workspace_id,
        Arc::new(maps),
        MetadataToken { parts: Vec::new() },
    )
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::entry::workspace_cache::cached_workspace;
    use crate::query::entry::workspace_cache::invalidate;
    use crate::query::runner::test_support;

    #[tokio::test]
    async fn cached_workspace_is_reused_until_metadata_moves() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("workspace cache test requires an isolated workspace database");
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded workspace cache workspace");

        let first = cached_workspace(&seeded.state, seeded.workspace_id)
            .await
            .expect("first workspace entry");
        let second = cached_workspace(&seeded.state, seeded.workspace_id)
            .await
            .expect("second workspace entry");
        assert!(Arc::ptr_eq(&first, &second));

        let people = first
            .schema()
            .objects()
            .iter()
            .find(|object| object.name_singular == "person")
            .expect("person object in cached blueprint");
        let cached_people_id = people.id;

        sqlx::query(sqlx::AssertSqlSafe(
            "UPDATE core.\"fieldMetadata\" SET \"updatedAt\" = now() + interval '10 second' \
             WHERE \"workspaceId\" = $1",
        ))
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("bump field metadata version");

        let third = cached_workspace(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace entry after metadata moved");
        assert!(!Arc::ptr_eq(&first, &third));
        assert_eq!(
            third
                .schema()
                .objects()
                .iter()
                .find(|object| object.name_singular == "person")
                .expect("person object after rebuild")
                .id,
            cached_people_id
        );
        assert_eq!(
            third
                .maps()
                .field_metadata_maps
                .by_universal_identifier
                .len(),
            first
                .maps()
                .field_metadata_maps
                .by_universal_identifier
                .len()
        );

        invalidate(&seeded.workspace_id);
        let fourth = cached_workspace(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace entry after invalidation");
        assert!(!Arc::ptr_eq(&third, &fourth));
    }
}
